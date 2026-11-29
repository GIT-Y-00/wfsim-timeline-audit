# WFSim 时间线审计复现

源码基准为 `magenie33/wfsim` 的 `6b3e0c6c3686c8ea3ec617f2558720a54fd17543`。在该工作目录使用 PowerShell 运行。需 Git、mise 和可用的 Windows MSVC 链接器。仓库通过 `mise.toml` 固定 Rust 1.97.1。

在审计仓库根目录获取 WFSim 并运行全部 8 个复现测试。

```powershell
git clone https://github.com/magenie33/wfsim.git wfsim
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\run.ps1
```

脚本默认在 `.wfsim-audit-tools/worktree` 创建或复用固定提交的验证检出，并将工具链和依赖缓存放在同一个运行目录下。脚本优先使用其中的 `mise/bin/mise.exe`，也可使用 PATH 上的 mise 或用 `-MisePath` 指定。首次运行可能需要下载 Rust 或 Cargo 依赖。

已有 WFSim 检出时，可用 `-RepoPath` 指定其根目录，用 `-WorkDirectory` 复用已有验证目录和缓存。相对路径以调用命令时的目录为准。下面是 WFSim 检出和验证目录都位于上一级目录时的用法。

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\run.ps1 -RepoPath ..\wfsim -WorkDirectory ..\.wfsim-audit-tools -Filter audit_timeline_tl04_magnetic_first_tick
```

调试时可在 IDE 中打开验证检出。Rust 用例会载入 `engine/src/fight/tests/formation_and_spread.rs`，控制台会输出实际伤害、提交时刻和宽窄窗口对照。需要调整夹具时编辑本目录中的 Rust 源文件，脚本重跑时会同步到验证检出。

| 文档 | 测试筛选名 | Rust 文件 |
| --- | --- | --- |
| TL-01 | `audit_timeline_tl01_electricity_window` | [electricity_window.rs](electricity_window.rs) |
| TL-02 | `audit_timeline_tl02_magnetic_expiry` | [timeline_probes.rs](timeline_probes.rs) |
| TL-03 | `audit_timeline_tl03_planar_chain` | [timeline_probes.rs](timeline_probes.rs) |
| TL-04 | `audit_timeline_tl04_magnetic_first_tick` | [timeline_probes.rs](timeline_probes.rs) |
| TL-05 / TL-06 | `audit_timeline_tl05_tl06_tail_chain` | [timeline_probes.rs](timeline_probes.rs) |
| TL-07A | `audit_timeline_tl07a_tail_entities` | [timeline_probes.rs](timeline_probes.rs) |
| TL-07B | `audit_timeline_tl07b_second_seat_dot` | [timeline_probes.rs](timeline_probes.rs) |
| TL-08 | `audit_timeline_tl08_corpse_deduplication` | [timeline_probes.rs](timeline_probes.rs) |

默认测试断言审计版本的实际行为。通过表示已观察到文档描述的现象。用 `-Filter` 可单独运行一个测试。

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\run.ps1 -Filter audit_timeline_tl04_magnetic_first_tick
```

TL-01 还保留了一个断言修复后行为的回归测试。它在基准提交上应因宽窗口产生 1.75 s 电弧、分窗无电弧而失败。

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\run.ps1 -Filter earlier_radial_kill_cancels_later_electric_tick_independent_of_window
```
