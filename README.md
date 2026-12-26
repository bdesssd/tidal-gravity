# 潮汐 · Tidal Gravity

用三颗球画出八字轨道，或让两颗绕行的球一边运动一边发波。两个 Rust 桌面程序都支持中文界面、自由布点、跟随镜头和实时缩放。

## 下载与运行

| 下载 | 适用平台 | 解压后打开 |
| --- | --- | --- |
| [高精度拖尾版](downloads/Tidal-Trails-Windows.zip) | Windows x64 | Tidal-Trails.exe，保留旁边的 DLL |
| [高精度拖尾版](downloads/Tidal-arm64.zip) | macOS，Apple 芯片 | Tidal.app，可拖入「应用程序」 |
| [波纹版](downloads/Tidal-Waves-Windows.zip) | Windows x64 | Tidal-Waves.exe |
| [120 份三体存档](downloads/Orbits-120.zip) | 两个平台的拖尾版 | 解压后在程序内选择「导入存档」 |

点击链接后在 GitHub 文件页选择下载原始文件。各包的 [SHA-256 校验值](downloads/SHA256SUMS) 可用于检查文件完整性。Mac 包已做本地签名，未经 Apple 公证，下载后可能受到系统限制。Windows 使用 DirectX 12，遇到图形适配问题可加参数 `--software`。

## 第一次运行

1. 在拖尾版中导入 `orbits/存档/01_Figure-8.tidal`，点继续。三球会沿同一条八字轨道追逐。
2. 比较 A、B 文件夹中相同编号的存档。两组使用相同内部运动，B 组额外叠加了整体平移。
3. 在波纹版选择「双球示例」，暂停后切换「波纹干涉」和「距离衰减」。在侧视剖面观察合成位移的变化。

![视频中二十组平面运动的数值复算](orbits/总览.png)

## 轨道库

- [50 份质心静止](orbits/A-质心静止) 和 [50 份整体平移](orbits/B-整体平移) 来自同一批自由落体解。[索引与校验值](orbits/轨道索引.csv) 包含原表编号、缩放、平移与模拟周期。研究数据见 [Hristov 等人的论文](https://arxiv.org/abs/2308.16159) 和 [作者数据库](https://db2.fmi.uni-sofia.bg/3bodyfree/)。
- [另外 20 份](orbits/存档) 根据 [彭导分享的视频参数卡](https://www.bilibili.com/video/BV1ag1vBaELo/) 做数值复算，排除了三维解和非周期的毕达哥拉斯三体。[初值](orbits/初值.json) 使用 G=1，q 先列三对位置，再列三对速度。[换算表](orbits/索引.csv) 给出时间、尺度及参考系转角。03 齿轮为[近似解](https://www.threebodyorbits.com/orbit/sheen2016_gear_inside_oval_1_1_1)，08、09、11 在旋转系闭合，在惯性系会整体转动。04 和 12 沿用原片的同一名称，初值不同。
- 保存和续算使用 512 位不代表原始初值有 512 位有效精度。复现实验时保留存档里的边界、合球和碰撞设置。读档后点继续，重新导入可回到初始时刻。

## 计算方法

[拖尾版源码](trails) 使用逐对牛顿引力。256 位和 512 位模式分别最高使用 72 阶和 128 阶泰勒积分，支持最多 80 颗球。全局高精度适合周期轨道对照。局部自适应根据力系数截断远处球对的展开，所有球仍同步推进。自动混合在小系统和密集近遇时退回全局计算。详见[三模式说明](trails/三模式说明.txt)。新策略使用 V6 存档，老程序需切回全局模式另存后才能读取。

[波纹版源码](waves) 使用 Leapfrog 和近距离线性引力核，最多 24 颗球。根据历史发射位置计算独立圆波或相位叠加。白线表示过零，波不反作用于球。模型用于演示二维标量波，不求解广义相对论引力波。波纹版有独立的引力和时间参数，不读取拖尾版存档。[操作及模型说明](waves/波纹缩放说明.txt)

![波纹模拟](waves/波纹缩放.png)

## 从源码构建

保留完整目录结构，拖尾版的测试会从同级 orbits 读取全部 120 个存档。

**Windows** 安装 Rust 的 x86_64-pc-windows-gnu 工具链和 MinGW-w64，确保 gcc 和 dlltool 在 PATH。在仓库根目录运行 PowerShell 脚本 `./build-windows.ps1`。默认输出到 `target/x86_64-pc-windows-gnu/release`。运行库在 `trails/runtime`。

**Apple Silicon** 安装 Xcode 命令行工具、Rust 和 Homebrew 的 mpfr、gmp。执行 `bash trails/build-mac.sh`，脚本运行测试、编译、打包动态库并本地签名，输出到 `trails/dist`。已在 Apple 芯片 MacBook Pro 验证启动。未提供 Intel 构建。

两平台拖尾版各通过 63 项测试，另有 2 项默认忽略。测试包含全部 120 个存档的原生读入、另存和一步续算对照，未逐个验证整周期。Windows 波纹版通过 18 项测试。

## 来源与许可

见[数据与依赖说明](trails/来源与许可.txt)、[字体许可](trails/assets/OFL.txt)、[数学库许可](trails/assets/COPYING.LESSER)和 [Windows 对应源包](trails/sources)。Mac 使用 Homebrew 的动态库，源代码可从 [MPFR](https://www.mpfr.org/) 与 [GMP](https://gmplib.org/) 获取。第三方许可分别适用。项目自有代码尚未指定公开授权协议。
