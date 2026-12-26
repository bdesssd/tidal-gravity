use std::ffi::{c_long, c_ulong};
use std::{
    cell::UnsafeCell,
    ffi::{CStr, CString, c_char},
    mem::MaybeUninit,
};
#[repr(C)]
struct Raw {
    i: c_long,
    s: i32,
    e: c_long,
    d: *mut u64,
}
type O = *mut Raw;
type I = *const Raw;
unsafe extern "C" {
    fn mpfr_init2(a: O, p: c_long);
    fn mpfr_clear(a: O);
    fn mpfr_set(a: O, b: I, r: i32) -> i32;
    fn mpfr_set_str(a: O, s: *const c_char, base: i32, r: i32) -> i32;
    fn mpfr_get_str(
        s: *mut c_char,
        e: *mut c_long,
        base: i32,
        n: usize,
        a: I,
        r: i32,
    ) -> *mut c_char;
    fn mpfr_free_str(s: *mut c_char);
    fn mpfr_set_si(a: O, b: c_long, r: i32) -> i32;
    fn mpfr_mul(a: O, b: I, c: I, r: i32) -> i32;
    fn mpfr_add(a: O, b: I, c: I, r: i32) -> i32;
    fn mpfr_sub(a: O, b: I, c: I, r: i32) -> i32;
    fn mpfr_div(a: O, b: I, c: I, r: i32) -> i32;
    fn mpfr_sqrt(a: O, b: I, r: i32) -> i32;
    fn mpfr_mul_2si(a: O, b: I, k: c_long, r: i32) -> i32;
    fn mpfr_mul_si(a: O, b: I, k: c_long, r: i32) -> i32;
    fn mpfr_div_ui(a: O, b: I, k: c_ulong, r: i32) -> i32;
    fn mpfr_cmp(a: I, b: I) -> i32;
    fn mpfr_zero_p(a: I) -> i32;
    fn mpfr_number_p(a: I) -> i32;
    fn mpfr_get_d(a: I, r: i32) -> f64;
}
pub struct F(UnsafeCell<Raw>);
// Each value owns its MPFR significand. No concurrent access to the same value.
unsafe impl Send for F {}
impl Drop for F {
    fn drop(&mut self) {
        unsafe { mpfr_clear(self.0.get()) }
    }
}
impl Clone for F {
    fn clone(&self) -> Self {
        let x = Self::new(self.bits());
        x.set(self);
        x
    }
}
impl F {
    pub fn new(p: i32) -> Self {
        unsafe {
            let mut a = MaybeUninit::uninit();
            mpfr_init2(a.as_mut_ptr(), p.into());
            let x = Self(UnsafeCell::new(a.assume_init()));
            x.int(0);
            x
        }
    }
    fn ptr(&self) -> O {
        self.0.get()
    }
    pub fn bits(&self) -> i32 {
        unsafe { (*self.ptr()).i as i32 }
    }
    pub fn good(&self) -> bool {
        unsafe { mpfr_number_p(self.ptr()) != 0 && (-65536..65536).contains(&self.exp()) }
    }
    pub fn exp(&self) -> i32 {
        unsafe {
            if mpfr_zero_p(self.ptr()) != 0 {
                -4096
            } else {
                (*self.ptr()).e.clamp(i32::MIN.into(), i32::MAX.into()) as i32
            }
        }
    }
    pub fn read(&self, s: &str, base: i32) -> bool {
        if s.len() > 180 {
            return false;
        }
        let Ok(c) = CString::new(s) else { return false };
        unsafe { mpfr_set_str(self.ptr(), c.as_ptr(), base, 0) == 0 && self.good() }
    }
    pub fn string(&self, base: i32, n: usize) -> String {
        unsafe {
            if mpfr_zero_p(self.ptr()) != 0 {
                return "0".into();
            }
            let mut e = 0;
            let ptr = mpfr_get_str(std::ptr::null_mut(), &mut e, base, n, self.ptr(), 0);
            let digits = CStr::from_ptr(ptr).to_str().unwrap().to_string();
            mpfr_free_str(ptr);
            let sign = if digits.starts_with('-') { "-" } else { "" };
            let d = digits.trim_start_matches('-');
            if base == 16 {
                format!("{sign}0.{d}@{e}")
            } else {
                format!("{sign}{}.{}e{}", &d[..1], &d[1..], e - 1)
            }
        }
    }
    pub fn screen(&self) -> f64 {
        unsafe { mpfr_get_d(self.ptr(), 0) }
    }
    pub fn set(&self, b: &F) {
        unsafe {
            mpfr_set(self.ptr(), b.ptr(), 0);
        }
    }
    pub fn int(&self, k: i32) {
        unsafe {
            mpfr_set_si(self.ptr(), k.into(), 0);
        }
    }
    pub fn cmp(&self, b: &F) -> i32 {
        unsafe { mpfr_cmp(self.ptr(), b.ptr()) }
    }
    pub fn mul(&self, b: &F, c: &F) {
        unsafe {
            mpfr_mul(self.ptr(), b.ptr(), c.ptr(), 0);
        }
    }
    pub fn add(&self, b: &F, c: &F) {
        unsafe {
            mpfr_add(self.ptr(), b.ptr(), c.ptr(), 0);
        }
    }
    pub fn sub(&self, b: &F, c: &F) {
        unsafe {
            mpfr_sub(self.ptr(), b.ptr(), c.ptr(), 0);
        }
    }
    pub fn div(&self, b: &F, c: &F) {
        unsafe {
            mpfr_div(self.ptr(), b.ptr(), c.ptr(), 0);
        }
    }
    pub fn sqrt(&self, b: &F) {
        unsafe {
            mpfr_sqrt(self.ptr(), b.ptr(), 0);
        }
    }
    pub fn shift(&self, b: &F, k: i32) {
        unsafe {
            mpfr_mul_2si(self.ptr(), b.ptr(), k.into(), 0);
        }
    }
    pub fn times(&self, b: &F, k: i32) {
        unsafe {
            mpfr_mul_si(self.ptr(), b.ptr(), k.into(), 0);
        }
    }
    pub fn over(&self, b: &F, k: usize) {
        unsafe {
            mpfr_div_ui(self.ptr(), b.ptr(), k as c_ulong, 0);
        }
    }
}
unsafe extern "C" {
    fn mpfr_floor(a: O, b: I) -> i32;
    fn mpfr_cbrt(a: O, b: I, r: i32) -> i32;
    fn mpfr_sin_cos(a: O, b: O, c: I, r: i32) -> i32;
    fn mpfr_const_pi(a: O, r: i32) -> i32;
}
impl F {
    pub fn num(p: i32, n: i32) -> Self {
        let x = Self::new(p);
        x.int(n);
        x
    }
    pub fn decimal(p: i32, v: impl ToString) -> Self {
        let x = Self::new(p);
        assert!(x.read(&v.to_string(), 10));
        x
    }
    pub fn cast(&self, p: i32) -> Self {
        let x = Self::new(p);
        x.set(self);
        x
    }
    pub fn plus(&self, b: &F) -> Self {
        let x = Self::new(self.bits());
        x.add(self, b);
        x
    }
    pub fn minus(&self, b: &F) -> Self {
        let x = Self::new(self.bits());
        x.sub(self, b);
        x
    }
    pub fn by(&self, b: &F) -> Self {
        let x = Self::new(self.bits());
        x.mul(self, b);
        x
    }
    pub fn ratio(&self, b: &F) -> Self {
        let x = Self::new(self.bits());
        x.div(self, b);
        x
    }
    pub fn sq(&self) -> Self {
        self.by(self)
    }
    pub fn root(&self) -> Self {
        let x = Self::new(self.bits());
        x.sqrt(self);
        x
    }
    pub fn scale(&self, k: i32) -> Self {
        let x = Self::new(self.bits());
        x.times(self, k);
        x
    }
    pub fn split(&self, k: usize) -> Self {
        let x = Self::new(self.bits());
        x.over(self, k);
        x
    }
    pub fn floor(&self) -> Self {
        let x = Self::new(self.bits());
        unsafe {
            mpfr_floor(x.ptr(), self.ptr());
        }
        x
    }
    pub fn cube_root(&self) -> Self {
        let x = Self::new(self.bits());
        unsafe {
            mpfr_cbrt(x.ptr(), self.ptr(), 0);
        }
        x
    }
    pub fn trig(&self) -> [F; 2] {
        let x = Self::new(self.bits());
        let y = Self::new(self.bits());
        unsafe {
            mpfr_sin_cos(y.ptr(), x.ptr(), self.ptr(), 0);
        }
        [x, y]
    }
    pub fn pi(p: i32) -> F {
        let x = Self::new(p);
        unsafe {
            mpfr_const_pi(x.ptr(), 0);
        }
        x
    }
    pub fn sign(&self) -> i32 {
        unsafe {
            if mpfr_zero_p(self.ptr()) != 0 {
                0
            } else {
                (*self.ptr()).s
            }
        }
    }
    pub fn absval(&self) -> Self {
        self.scale(if self.sign() < 0 { -1 } else { 1 })
    }
}
