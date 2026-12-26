use super::*;
use crate::{Lab, Mode};
use std::{
    collections::BTreeSet,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Instant,
};
const MAX: usize = 64 * 1024 * 1024;
const HEADER: &[u8] = b"TIDAL\0\x01\0";
const V6: &[u8] = b"TIDAL\0\x06\0";
const V5: &[u8] = b"TIDAL\0\x05\0";
const V4: &[u8] = b"TIDAL\0\x04\0";
const V3: &[u8] = b"TIDAL\0\x03\0";
const V2: &[u8] = b"TIDAL\0\x02\0";
type R<T> = Result<T, ()>;
fn check(b: bool) -> R<()> {
    b.then_some(()).ok_or(())
}
// Fixed-width little endian, identical traversal for both directions.
struct Stream {
    bytes: Vec<u8>,
    read: bool,
    pos: usize,
}
impl Stream {
    fn word(&mut self, x: &mut u64) -> R<()> {
        check(self.pos + 8 <= MAX)?;
        if self.read {
            *x = u64::from_le_bytes(
                self.bytes
                    .get(self.pos..self.pos + 8)
                    .ok_or(())?
                    .try_into()
                    .unwrap(),
            );
        } else {
            self.bytes.extend(x.to_le_bytes());
        }
        self.pos += 8;
        Ok(())
    }
    fn count(&mut self, n: usize, max: usize) -> R<usize> {
        let mut v = n as u64;
        self.word(&mut v)?;
        check(v <= max as u64)?;
        Ok(v as usize)
    }
    fn flag(&mut self, v: &mut bool) -> R<()> {
        let b = self.count(*v as usize, 1)?;
        if self.read {
            *v = b != 0
        }
        Ok(())
    }
    fn num(&mut self, x: &mut f64, l: f64, h: f64) -> R<()> {
        let mut bits = x.to_bits();
        self.word(&mut bits)?;
        if self.read {
            *x = f64::from_bits(bits)
        }
        check((l..=h).contains(x))
    }
    fn vec(&mut self, x: &mut V, max: f64) -> R<()> {
        for k in x {
            self.num(k, -max, max)?
        }
        Ok(())
    }
    fn transfer(&mut self, l: &mut Lab) -> R<()> {
        let mut edit = l.mode == Mode::Edit;
        self.flag(&mut edit)?;
        if self.read {
            l.mode = if edit { Mode::Edit } else { Mode::Pause };
            l.hold = !edit;
        }
        let fault = self.count(
            match l.fault {
                None => 0,
                Some(Fault::Collision) => 1,
                Some(Fault::Exhausted) => 2,
                Some(Fault::Crowded) => 3,
                Some(Fault::Invalid) => 4,
            },
            4,
        )?;
        if self.read {
            l.fault = [
                None,
                Some(Fault::Collision),
                Some(Fault::Exhausted),
                Some(Fault::Crowded),
                Some(Fault::Invalid),
            ][fault]
        }
        let w = &mut l.world;
        for x in [
            &mut w.periodic,
            &mut w.elastic,
            &mut w.merge,
            &mut l.deleting,
            &mut l.click_add,
            &mut l.selecting,
        ] {
            self.flag(x)?
        }
        check(l.deleting as u8 + l.click_add as u8 + l.selecting as u8 <= 1)?;
        self.num(&mut w.mass, 0., 5.)?;
        self.num(&mut w.speed, 0., 400.)?;
        self.num(&mut w.rate, 0., 40.)?;
        self.num(&mut l.speed, 0., 300.)?;
        self.num(&mut l.playback, 0.25, 4.)?;
        self.num(&mut l.custom_mass, 0., 100.)?;
        self.num(&mut l.custom_speed, 0., 2000.)?;
        self.num(&mut l.lag, -1e-8, 1e9)?;
        self.vec(&mut l.offset, 1e9)?;
        let v6 = self.bytes.starts_with(V6);
        let dense = v6 || self.bytes.starts_with(V5);
        if v6 {
            w.strategy = self.count(w.strategy, 2)?;
        }
        let mut v4 = self.bytes.starts_with(V4) || w.precision >= 3 && !self.read;
        if dense {
            self.flag(&mut v4)?;
            self.flag(&mut l.folded)?;
        }
        let v3 = dense || v4 || self.bytes.starts_with(V3);
        if v3 {
            w.precision = self.count(w.precision, if v4 { 4 } else { 2 })?;
            w.area = self.count(w.area, 4)?;
            check(matches!(w.area, 1 | 2 | 4))?;
            self.num(&mut l.zoom, 1., 8.)?;
            self.vec(&mut l.pan, 2560.)?;
            for k in 0..2 {
                check(l.pan[k].abs() <= w.dims()[k] * 0.5 * (1. - 1. / l.zoom) + 1e-8)?;
            }
            self.flag(&mut l.wide)?;
        }
        let extended = v3 || self.bytes.starts_with(V2);
        if extended {
            let r = self.count(l.range, EXTENDED)?;
            check(matches!(r, 300 | 3000 | 30000))?;
            if self.read {
                l.range = r;
            }
        }
        let trail = self.count(l.trail, l.range)?;
        if self.read {
            l.trail = trail
        }
        let n = self.count(l.points.len(), LIMIT)?;
        if self.read {
            l.points.resize(n, [0.; 2])
        }
        for p in &mut l.points {
            self.vec(p, 1e8)?;
        }
        let chosen = self.count(l.chosen.map_or(0, |i| i + 1), if edit { n } else { 0 })?;
        if self.read {
            l.chosen = chosen.checked_sub(1)
        }
        let np = self.count(l.params.len(), n)?;
        if self.read {
            l.params.resize(np, None)
        }
        for p in &mut l.params {
            let mut has = p.is_some();
            self.flag(&mut has)?;
            if has {
                let (mut m, mut s, mut base) = p.unwrap_or_default();
                self.num(&mut base, 0., 5.)?;
                self.num(&mut m, base, 100.)?;
                self.num(&mut s, 0., 2000.)?;
                check(relative(base, m) <= 1e8)?;
                if self.read {
                    *p = Some((m, s, base))
                }
            }
        }
        for a in [
            &mut w.seed,
            &mut w.serial,
            &mut w.ticks,
            &mut w.attempts,
            &mut w.full,
            &mut w.links,
            &mut w.local,
        ] {
            self.word(a)?
        }
        check(
            (1..1 << 60).contains(&w.serial)
                && w.ticks < 1 << 45
                && [w.attempts, w.full, w.links, w.local]
                    .into_iter()
                    .all(|n| n < 1 << 62),
        )?;
        for a in &mut w.credit {
            self.num(a, 0., 1.)?
        }
        self.flag(&mut w.started)?;
        self.num(&mut w.partial, 0., DT)?;
        self.num(&mut w.next, MIN_H, DT)?;
        self.num(&mut w.min_h, 0., DT)?;
        check(w.started || w.partial == 0.)?;
        let now = w.ticks as f64 * DT + w.partial;
        let mut focus = w.focus.unwrap_or(0);
        self.word(&mut focus)?;
        let nb = self.count(w.balls.len(), if edit { 0 } else { LIMIT })?;
        if self.read {
            w.balls.resize_with(nb, || Ball::new([0.; 2], [0.; 2]))
        }
        check((if edit { n } else { nb }) <= LONG_LIMIT || l.range == MAX_TRAIL)?;
        let mut ids = BTreeSet::new();
        for b in &mut w.balls {
            self.word(&mut b.id)?;
            if v3 {
                for c in &mut b.carry {
                    self.num(c, -0.25, 0.25)?;
                }
            }
            check(b.id > 0 && b.id < w.serial && ids.insert(b.id))?;
            self.vec(&mut b.p, 1e9)?;
            self.vec(&mut b.v, 1e15)?;
            self.num(&mut b.spin, -1e35, 1e35)?;
            self.num(&mut b.units, 1., 1e10)?;
            self.num(&mut b.radius, 5., 20000.)?;
            check((size_of_ball(b.units) - b.radius).abs() < 1e-7)?;
            let mut exact = b.exact.is_some();
            self.flag(&mut exact)?;
            if exact {
                let (mut g, mut m) = b.exact.unwrap_or_default();
                self.num(&mut g, 0., 5.)?;
                self.num(&mut m, g, 1e12)?;
                check(if g > 0. {
                    (g * b.units - m).abs() < 1e-8 * m.max(1.)
                } else {
                    m <= b.units
                })?;
                if self.read {
                    b.exact = Some((g, m))
                }
            }
            if extended {
                let size = self.count(
                    b.older.len(),
                    if nb <= LONG_LIMIT {
                        if dense { MAX / 24 } else { 13000 }
                    } else {
                        0
                    },
                )?;
                if self.read {
                    check(size * 24 <= self.bytes.len() - self.pos)?;
                    b.older.resize(size, (0., [0.; 2]));
                }
                let mut floor = (now - 1001.).max(0.);
                for (t, p) in &mut b.older {
                    self.num(t, floor, now)?;
                    floor = if dense { *t } else { *t + 0.07999 };
                    self.vec(p, 1e9)?;
                }
            }
            let nt = self.count(b.trail.len(), MAX / 24)?;
            if self.read {
                check(nt * 24 <= self.bytes.len() - self.pos)?;
                b.trail.resize(nt, (0., [0.; 2]))
            }
            let mut low = (now - TRAIL_BUFFER - DT - 1e-8).max(0.);
            for (t, p) in &mut b.trail {
                self.num(t, low, now)?;
                low = *t;
                self.vec(p, 1e9)?
            }
            if let Some(last) = b.older.back() {
                check(b.trail.front().is_some_and(|a| a.0 >= last.0))?;
            }
        }
        if self.read {
            check(focus == 0 || ids.contains(&focus))?;
            w.focus = (focus != 0).then_some(focus);
        }
        let mut pairs: Vec<_> = w
            .passing
            .iter()
            .copied()
            .filter(|(a, b)| ids.contains(a) && ids.contains(b))
            .collect();
        let count = self.count(pairs.len(), nb * nb.saturating_sub(1) / 2)?;
        if self.read {
            pairs.resize(count, (0, 0))
        }
        for (mut a, mut b) in pairs {
            self.word(&mut a)?;
            self.word(&mut b)?;
            check(a != b && ids.contains(&a) && ids.contains(&b))?;
            if self.read {
                check(w.passing.insert((a, b)))?
            }
        }
        if v4 {
            check(w.precision >= 3 && n <= many::CAP && nb <= many::CAP)?;
            self.flag(&mut l.once)?;
            if !edit {
                if self.read {
                    let text = std::str::from_utf8(&self.bytes[self.pos..]).map_err(|_| ())?;
                    let h = many::High::restore(w, text)?;
                    if let Some((id, m, _, _, _)) = h.status() {
                        l.catalog = id;
                        l.moving = m
                    }
                    l.high = Some(h);
                    self.pos = self.bytes.len();
                } else {
                    let text = l.high.as_ref().ok_or(())?.store();
                    self.bytes.extend(text.as_bytes());
                    self.pos = self.bytes.len();
                    check(self.pos <= MAX)?;
                }
            }
        }
        Ok(())
    }
}
impl Lab {
    pub(super) fn encode(&mut self) -> R<Vec<u8>> {
        self.limit_trails();
        self.prep();
        let mut s = Stream {
            bytes: if self.world.strategy != 0 {
                V6
            } else if self.world.precision > 0
                || self.folded
                || self.world.balls.iter().any(|b| {
                    b.older.len() > 13000
                        || b.older
                            .iter()
                            .zip(b.older.iter().skip(1))
                            .any(|(a, b)| b.0 - a.0 < 0.07999)
                })
            {
                V5
            } else if self.world.area != 1
                || self.zoom != 1.
                || self.wide
                || self.world.precision > 0
                || self.world.balls.iter().any(|b| b.carry != [0.; 4])
            {
                V3
            } else if self.range > MAX_TRAIL || self.world.balls.iter().any(|b| !b.older.is_empty())
            {
                V2
            } else {
                HEADER
            }
            .to_vec(),
            pos: HEADER.len(),
            read: false,
        };
        s.transfer(self)?;
        s.bytes.extend(crc32fast::hash(&s.bytes).to_le_bytes());
        Ok(s.bytes)
    }
    pub(super) fn decode(mut data: Vec<u8>) -> R<Self> {
        check(
            (data.starts_with(V6)
                || data.starts_with(V5)
                || data.starts_with(V4)
                || data.starts_with(HEADER)
                || data.starts_with(V3)
                || data.starts_with(V2))
                && data.len() <= MAX + 4,
        )?;
        let n = data.len() - 4;
        check(crc32fast::hash(&data[..n]).to_le_bytes() == data[n..])?;
        data.truncate(n);
        let mut s = Stream {
            bytes: data,
            pos: HEADER.len(),
            read: true,
        };
        let mut out = Self::new();
        s.transfer(&mut out)?;
        check(s.pos == s.bytes.len())?;
        Ok(out)
    }
    fn import(&mut self, path: &Path) -> R<()> {
        let mut bytes = Vec::new();
        fs::File::open(path)
            .map_err(|_| ())?
            .take((MAX + 5) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| ())?;
        if bytes.starts_with(b"T3MP1 ") {
            let state = crate::session::Session::read(std::str::from_utf8(&bytes).map_err(|_| ())?)
                .ok_or(())?;
            self.import_old(state)
        } else {
            *self = Self::decode(bytes)?;
        }
        Ok(())
    }
    pub(crate) fn archive_dialog(&mut self, save: bool) {
        let action = || -> R<Option<&'static str>> {
            let data = if save { Some(self.encode()?) } else { None };
            let Some(path) = dialog(save)? else {
                return Ok(None);
            };
            if let Some(bytes) = data {
                atomic(&path, &bytes)?;
                Ok(Some("已保存当前帧"))
            } else {
                self.import(&path)?;
                Ok(Some("已导入存档"))
            }
        };
        let mut action = action;
        if let Some(msg) = action().unwrap_or(Some(if save {
            "保存失败，请检查路径或存档大小"
        } else {
            "导入失败，文件损坏或版本不支持"
        })) {
            self.notice = Some((Instant::now(), msg))
        }
        self.last = Instant::now();
    }
}
fn atomic(path: &Path, data: &[u8]) -> R<()> {
    let tmp = path.with_file_name(format!(
        ".tidal-{}-{}.tmp",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| ())?
            .as_nanos()
    ));
    let mut f = fs::File::create_new(&tmp).map_err(|_| ())?;
    let result = f.write_all(data).and_then(|_| f.sync_all());
    drop(f);
    if result.and_then(|_| fs::rename(&tmp, path)).is_err() {
        let _ = fs::remove_file(tmp);
        return Err(());
    }
    Ok(())
}
#[cfg(target_os = "macos")]
fn dialog(save: bool) -> R<Option<PathBuf>> {
    let pick = if save {
        r#"choose file name with prompt "保存当前帧" default name "潮汐.tidal""#
    } else {
        r#"choose file with prompt "导入潮汐存档 (.tidal / .t3mp)""#
    };
    let script =
        format!("try\nreturn POSIX path of ({pick})\non error number -128\nreturn \"\"\nend try");
    let out = std::process::Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .output()
        .map_err(|_| ())?;
    check(out.status.success())?;
    let path = String::from_utf8(out.stdout).map_err(|_| ())?;
    let path = path.trim_end_matches(['\r', '\n']);
    if path.is_empty() {
        Ok(None)
    } else {
        Ok(Some(PathBuf::from(path)))
    }
}
#[cfg(windows)]
fn dialog(save: bool) -> R<Option<PathBuf>> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::UI::{Controls::Dialogs::*, Input::KeyboardAndMouse::GetActiveWindow};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let filter = wide(if save {
        "潮汐存档 (*.tidal)\0*.tidal\0"
    } else {
        "潮汐存档 (*.tidal, *.t3mp)\0*.tidal;*.t3mp\0"
    });
    let ext = wide("tidal");
    let title = wide(if save {
        "保存当前帧"
    } else {
        "导入存档"
    });
    let mut path = vec![0u16; 32768];
    unsafe {
        let mut o: OPENFILENAMEW = std::mem::zeroed();
        o.lStructSize = std::mem::size_of_val(&o) as u32;
        o.hwndOwner = GetActiveWindow();
        o.lpstrTitle = title.as_ptr();
        o.lpstrFilter = filter.as_ptr();
        o.lpstrDefExt = ext.as_ptr();
        o.lpstrFile = path.as_mut_ptr();
        o.nMaxFile = path.len() as u32;
        o.nFilterIndex = 1;
        o.Flags = OFN_NOCHANGEDIR
            | OFN_EXPLORER
            | OFN_HIDEREADONLY
            | OFN_PATHMUSTEXIST
            | if save {
                OFN_OVERWRITEPROMPT
            } else {
                OFN_FILEMUSTEXIST
            };
        let ok = if save {
            GetSaveFileNameW(&mut o)
        } else {
            GetOpenFileNameW(&mut o)
        };
        if ok == 0 {
            check(CommDlgExtendedError() == 0)?;
            return Ok(None);
        }
    }
    let end = path.iter().position(|&x| x == 0).ok_or(())?;
    let p = PathBuf::from(std::ffi::OsString::from_wide(&path[..end]));
    check(p.extension().is_some_and(|e| {
        e.eq_ignore_ascii_case("tidal") || (!save && e.eq_ignore_ascii_case("t3mp"))
    }))?;
    Ok(Some(p))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_and_ten_second_trails() {
        let legacy = include_bytes!("../三秒双星.tidal");
        let mut old = Lab::decode(legacy.to_vec()).unwrap();
        assert_eq!(old.trail, 90);
        assert_eq!(old.encode().unwrap(), legacy);
        old.toggle();
        old.world.step();
        let bytes = include_bytes!("../星群.tidal");
        let mut previous = Lab::decode(bytes.to_vec()).unwrap();
        assert_eq!(previous.trail, 46);
        assert_eq!(previous.encode().unwrap(), bytes);
        previous.toggle();
        for _ in 0..120 {
            previous.world.step();
        }
        let mut l = Lab::new();
        l.world = World::new(27);
        l.world.periodic = false;
        l.world.rate = 0.;
        l.speed = 0.;
        l.points = vec![[440., 360.], [840., 360.]];
        l.trail = MAX_TRAIL;
        assert_eq!(l.trail, 300);
        l.toggle();
        let v = (G / 800.).sqrt();
        l.world.balls[0].v = [0., -v];
        l.world.balls[1].v = [0., v];
        for _ in 0..1443 {
            l.world.step();
            if l.world.ticks >= 1200 {
                for b in &l.world.balls {
                    let age = l.world.ticks as f64 * DT - b.trail.front().unwrap().0;
                    assert!(age >= 10. - 1e-9 && age <= TRAIL_BUFFER + DT + 1e-9);
                }
            }
        }
        let data = l.encode().unwrap();
        if std::env::var_os("TIDAL_TEN_SAMPLE").is_some() {
            atomic(Path::new("十秒双星.tidal"), &data).unwrap();
        }
        let mut b = Lab::decode(data.clone()).unwrap();
        assert_eq!(b.trail, 300);
        assert!(b.mode == Mode::Pause);
        assert_eq!(b.encode().unwrap(), data);
        b.toggle();
        for _ in 0..120 {
            b.world.step();
            l.world.step();
        }
        assert_eq!(b.encode().unwrap(), l.encode().unwrap());
    }
    #[test]
    fn resume_and_emit() {
        let mut l = Lab::new();
        l.world = World::new(473);
        l.world.periodic = false;
        l.world.rate = 16.;
        l.example();
        l.chosen = Some(14);
        l.trail = 46;
        l.playback = 1.75;
        l.custom_mass = 6.2;
        l.params = vec![Some((3., 67., 1.))];
        l.toggle();
        for _ in 0..240 {
            l.world.step();
            l.camera(DT);
        }
        l.lag = 0.003;
        let bytes = l.encode().unwrap();
        if std::env::var_os("TIDAL_SAMPLE").is_some() {
            atomic(Path::new("星群.tidal"), &bytes).unwrap()
        }
        let mut other = Lab::decode(bytes.clone()).unwrap();
        assert!(other.mode == Mode::Pause && other.hold);
        assert_eq!(bytes, other.encode().unwrap());
        other.toggle();
        let old = l.world.serial;
        for _ in 0..240 {
            l.world.step();
            other.world.step();
            l.camera(DT);
            other.camera(DT);
        }
        assert!(l.world.serial >= old + 31);
        assert_eq!(l.encode().unwrap(), other.encode().unwrap());
    }
    #[test]
    fn edit_and_start() {
        let mut a = Lab::new();
        a.world.mass = 2.;
        a.points = vec![[300., 300.], [420., 200.]];
        a.chosen = Some(0);
        a.params = vec![Some((6., 0., 2.))];
        a.click_add = true;
        let mut b = Lab::decode(a.encode().unwrap()).unwrap();
        assert!(b.mode == Mode::Edit);
        b.toggle();
        a.toggle();
        assert_eq!(b.world.balls[0].units, 3.);
        assert_eq!(a.encode().unwrap(), b.encode().unwrap());
    }
    #[test]
    fn mid_tick() {
        let mut a = Lab::new();
        a.world.elastic = false;
        a.points = vec![[300., 200.], [310., 202.], [700., 300.]];
        a.speed = 0.;
        a.toggle();
        a.world.balls[0].v[0] = 8000.;
        while a.world.partial == 0. {
            assert!(!a.world.attempt().unwrap())
        }
        assert!(!a.world.passing.is_empty());
        a.toggle();
        let mut b = Lab::decode(a.encode().unwrap()).unwrap();
        assert!(b.mode == Mode::Pause);
        for _ in 0..30 {
            a.world.step();
            b.world.step();
        }
        assert_eq!(a.encode().unwrap(), b.encode().unwrap());
    }
    #[test]
    fn reject_and_keep() {
        let mut a = Lab::new();
        a.example();
        a.toggle();
        let bytes = a.encode().unwrap();
        let mut bad = bytes.clone();
        bad[61] ^= 1;
        let p = std::env::temp_dir().join(format!("tidal-{}-检查.tidal", std::process::id()));
        atomic(&p, &bad).unwrap();
        assert!(a.import(&p).is_err());
        assert_eq!(a.encode().unwrap(), bytes);
        atomic(&p, &bytes).unwrap();
        a.import(&p).unwrap();
        assert_eq!(a.encode().unwrap(), bytes);
        fs::remove_file(p).unwrap();
        for n in [0, 8, 22, bytes.len() - 1] {
            assert!(Lab::decode(bytes[..n].to_vec()).is_err())
        }
        for (i, v) in [(6, 2), (8, 3), (72, f64::NAN.to_bits()), (160, u64::MAX)] {
            let mut d = bytes.clone();
            let n = d.len() - 4;
            d[i..i + 8].copy_from_slice(&u64::to_le_bytes(v));
            let h = crc32fast::hash(&d[..n]);
            d[n..].copy_from_slice(&h.to_le_bytes());
            assert!(Lab::decode(d).is_err());
        }
        a.world.balls[1].id = a.world.balls[0].id;
        assert!(a.encode().is_err());
    }
}
#[cfg(test)]
#[test]
fn millennium() {
    let bytes = include_bytes!("../十秒双星.tidal");
    let mut prior = Lab::decode(bytes.to_vec()).unwrap();
    assert_eq!(prior.trail, 300);
    assert_eq!(prior.encode().unwrap(), bytes);
    let mut l = Lab::new();
    l.world = World::new(122);
    l.world.periodic = false;
    l.world.mass = 0.01;
    l.world.merge = false;
    l.world.elastic = false;
    l.world.rate = 0.;
    l.trail = 30000;
    l.range = 30000;
    let r = 270f64;
    let v = (G * l.world.mass / (4. * r)
        * (1..10)
            .map(|i| 1. / (std::f64::consts::PI * i as f64 / 10.).sin())
            .sum::<f64>())
    .sqrt();
    for i in 0..10 {
        let (s, c) = (std::f64::consts::TAU * i as f64 / 10.).sin_cos();
        l.points.push([640. + r * c, 360. + r * s]);
    }
    l.toggle();
    for (i, b) in l.world.balls.iter_mut().enumerate() {
        let (s, c) = (std::f64::consts::TAU * i as f64 / 10.).sin_cos();
        b.v = [-v * s, v * c];
    }
    let start = Instant::now();
    for _ in 0..121200 {
        l.world.step();
    }
    assert_eq!(l.world.balls.len(), 10);
    let now = l.world.ticks as f64 * DT;
    let mut count = 0;
    for b in &l.world.balls {
        let span = now - b.older.front().unwrap().0;
        assert!(span >= 1000. && span <= 1000.5);
        assert!(now - b.trail.front().unwrap().0 >= 10.);
        count += b.trail.len() + b.older.len();
    }
    println!(
        "10x1010s time={:?} records={count} raw_bytes={}",
        start.elapsed(),
        24 * count
    );
    let data = l.encode().unwrap();
    println!("archive_bytes={}", data.len());
    if std::env::var_os("TIDAL_ULTRA").is_some() {
        atomic(Path::new("千秒星环.tidal"), &data).unwrap();
    }
    let mut b = Lab::decode(data.clone()).unwrap();
    assert_eq!(b.trail, 30000);
    assert_eq!(b.encode().unwrap(), data);
    let ctx = eframe::egui::Context::default();
    for length in [300, 3000, 30000] {
        b.trail = length;
        let mut times = vec![];
        for _ in 0..11 {
            use eframe::egui::*;
            let t = Instant::now();
            let output = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1220., 730.))),
                    ..Default::default()
                },
                |ctx| b.draw(ctx),
            );
            let _ = std::hint::black_box(ctx.tessellate(output.shapes, output.pixels_per_point));
            times.push(t.elapsed().as_secs_f64() * 1000.);
        }
        times.sort_by(f64::total_cmp);
        println!("duration={} cpu_ms={:.3}", length / 30, times[5]);
    }
    b.toggle();
    for _ in 0..120 {
        b.world.step();
        l.world.step();
    }
    let (x, y) = (l.encode().unwrap(), b.encode().unwrap());
    assert_eq!(x.iter().zip(&y).position(|(a, b)| a != b), None);
    assert_eq!(x.len(), y.len());
    b.toggle();
    b.random_ball().unwrap();
    assert_eq!(b.world.balls.len(), 11);
    assert!(b.limit_trails());
    assert_eq!(b.trail, 300);
    assert!(b.world.balls.iter().all(|b| b.older.capacity() == 0));
    let id = b.world.balls[10].id;
    b.world.remove_ball(id);
    assert!(!b.limit_trails());
    b.world.step();
    assert_eq!(b.trail, 300);
}
#[cfg(test)]
#[test]
fn precision_resume() {
    let mut l = Lab::decode(include_bytes!("../千秒星环.tidal").to_vec()).unwrap();
    assert_eq!(l.world.precision, 0);
    l.zoom_at(4., [223., -25.]);
    l.wide = true;
    for mode in [1, 2, 0] {
        let t = l.world.ticks;
        l.world.precision = mode;
        let start = Instant::now();
        for _ in 0..1200 {
            l.world.step();
        }
        println!("ten mode={mode} 10s={:?}", start.elapsed());
        assert_eq!(l.world.ticks, t + 1200);
        let bytes = l.encode().unwrap();
        let mut copy = Lab::decode(bytes).unwrap();
        assert_eq!(copy.world.precision, mode);
        for _ in 0..120 {
            l.world.step();
            copy.world.step();
        }
        assert_eq!(l.encode().unwrap(), copy.encode().unwrap());
    }
}
#[test]
fn area_transfer() {
    let mut l = Lab::new();
    l.set_area(4);
    l.points.push([5000., 2500.]);
    l.toggle();
    l.zoom_at(8., [2400., 1100.]);
    l.wide = true;
    let mut c = Lab::decode(l.encode().unwrap()).unwrap();
    assert_eq!(c.world.area, 4);
    assert_eq!(c.pan, l.pan);
    assert!(c.wide);
    assert_eq!(c.zoom, 8.);
    c.world.focus = Some(c.world.balls[0].id);
    for _ in 0..200 {
        c.camera(0.05);
    }
    assert_eq!(c.unproject([2560., 1440.]), [5000., 2500.]);
}
