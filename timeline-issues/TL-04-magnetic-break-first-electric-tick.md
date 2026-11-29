# TL-04 范围伤害触发的磁力破防首跳可能被后续伤害清除

核查版本为 [main · `6b3e0c6`](https://github.com/magenie33/wfsim/commit/6b3e0c6c3686c8ea3ec617f2558720a54fd17543)。建议优先级 P1。原引擎的分窗对照已复现首跳丢失。

## 现有程序逻辑

1. 径向电击或毒气使邻居破盾或破 Overguard 且未直接击杀时，`drain_area_procs` 调用 `push_break_proc`。存在磁力层时，该函数按磁力层数和防御池上限计算破防伤害，先施加允许触发的强制电击，然后提交破防直接伤害。直接包致死会走 `on_death`，后续防御池若再破裂则递归处理。[procs.rs（528–547 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/procs.rs#L528-L547) · [stacks.rs（168–200 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/stacks.rs#L168-L200) · [stacks.rs（233–285 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/stacks.rs#L233-L285)
2. 电击施加以零延迟写入到期时间。有可用 tick 且无既有的共享电击时钟时，首跳到期时间等于这次破防时间。已有合并时钟时，新层可能顺延至该时钟。[procs.rs（787–811 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/procs.rs#L787-L811) · [procs.rs（1009–1028 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/procs.rs#L1009-L1028) · [debuffs.rs（1110–1133 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/debuffs.rs#L1110-L1133)
3. 破防返回后，径向分发继续执行已收集的脉冲。新到期 DoT 仍留在 B 的局部队列里，直到后续 `process_ticks`。递归破防处理的是防御池，局部 tick 仍需单独调度。[procs.rs（434–446 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/procs.rs#L434-L446) · [procs.rs（510–550 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/procs.rs#L510-L550) · [磁力与电击机制（20–55 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/docs/mechanics/zh/magnetic-electricity.md#L20-L55)

## 反例与预期

平面布置 A、B、C，C 只在 B 的电击范围内。为 B 预置有效磁力和少量 Overguard，B 的生命足够撑过破防直接包和新首跳。B 允许电击、有效持续时间内至少有一跳，并且没有既有电击时钟。另设一个能够命中 B、但打不到 C 的脉冲源 D。

| 时刻 | 应有结果 | 现有调度可出现的结果 |
| --- | --- | --- |
| 0.25 s，A→B | Overguard 破裂。直接破防伤害执行，B 存活。B 的电击首跳同刻执行，C 收到一次电弧 | Overguard 和直接破防伤害正确结算。首跳留在 B 的 DoT 队列 |
| 0.75 s，D→B | 后续脉冲击杀 B，清除其后续电击 tick | 同一轮 drain 先执行致死脉冲。`on_death` 清除仍未执行的 0.25 s 首跳，C 少一次合法电弧 |

如果 D 没有击杀 B，迟到的 0.25 s 首跳仍可能读取 D 已改变的状态。

## 本地 Rust 验证

复现用例为 [`audit_timeline_tl04_magnetic_first_tick`](verification/timeline_probes.rs#L306)。从工作区根目录用以下命令运行。 [运行脚本](verification/run.ps1) · [环境说明](verification/README.md)

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\timeline-issues\verification\run.ps1 -Filter audit_timeline_tl04_magnetic_first_tick
```

平面坐标 A、B、C、D 分别为 0、2、4、−0.5 m。B 的生命为 1,000，Overguard 上限 100，当前值 10，有 10 层磁力且均于 1.5 s 过期。给 A、D 的待分发列表分别置入 0.25 s 基准伤害 20 的电弧和 0.75 s 基准伤害 100,000 的电弧。A、C、D 使用无限生命，其余触发关闭。

一次推进并分发两个脉冲时，B 的 0.25 s 磁力破防直接伤害和 0.75 s 死亡均有记录，C 无伤害。先处理到 0.50 s，并在这个边界再推进一次新入队的 B 首跳，再提交 D 的电弧时，C 在 0.25 s 收到一次电击。两次 B 都只死亡一次。

## 建议修改方向

- 把破防直接包结算后仍有效的首跳交给全场调度器，同一时刻产生的电弧及其他派生事件也纳入调度。推进到下一个较晚时刻前，结算所有按规则到期的事件。
- 调度时读取实际 `next_tick` 和宿主世代。破防直接包致死时，让死亡清理取消未执行的电击。保留既有共享电击时钟、免疫与持续时间规则。
- 对同刻递归破防与连锁提供确定的因果顺序和终止诊断，避免递归遍历后用较晚脉冲覆盖同刻状态。

## 开发者验收

- 置入 0.25 s 与 0.75 s 两个带时间的径向脉冲，验证 B 的破防直接伤害、B 首跳、C 受伤、B 死亡的提交顺序。比较一次 drain 与分窗处理的 C 伤害。
- 验证直接破防致死时 C 无电弧，已有共享时钟延后首跳，免疫和零有效 tick 时保持无首跳。原测试覆盖直接致死清理，可复用其状态及装配方式。[tests/formation_and_spread.rs（1986–2099 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/tests/formation_and_spread.rs#L1986-L2099)
