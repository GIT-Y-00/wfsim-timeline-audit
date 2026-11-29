# TL-02 早期范围伤害读取接收者的未来状态

核查版本为 [main · `6b3e0c6`](https://github.com/magenie33/wfsim/commit/6b3e0c6c3686c8ea3ec617f2558720a54fd17543)。建议优先级 P1。提前删除磁力的缺陷由本地源码确认。未来新增状态的具体武器路径需配合 TL-03 的端到端用例验证。

## 现有程序逻辑

- `settle_crowd_ticks` 可以先将接收者 B 推进到较晚的局部 tick。其 `process_ticks` 在该 tick 的时间调用 `mitigation(now)`，并提交伤害至当前 `TargetState`。[ticks.rs（566–588 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/ticks.rs#L566-L588) · [ticks.rs（689–715 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/ticks.rs#L689-L715) · [ticks.rs（1267–1278 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/ticks.rs#L1267-L1278)
- 范围脉冲随后以自身的 `pulse.at` 调用 B 当前的 `DebuffState::mitigation` 和 `TargetState::apply`。这两个对象已经包含局部 tick 或途中其他命中的状态修改。[procs.rs（465–506 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/procs.rs#L465-L506)
- `mitigation` 先执行破坏性的 `prune`，再按留存层数计算磁力、病毒和腐蚀等效果。`prune` 假定时间单调递进，过期磁力清空后还会移除 `last_disrupt_source`。较早的时间参数无法恢复已删除的层，也无法让仅记录到期时间的层回到施加前。[debuffs.rs（786–828 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/debuffs.rs#L786-L828) · [debuffs.rs（1704–1737 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/debuffs.rs#L1704-L1737) · [debuffs.rs（1979–2015 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/debuffs.rs#L1979-L2015)

## 反例 A — 尚未过期的磁力提前丢失

1. B 有足量 Overguard，10 层磁力均在 0.60 s 到期。A 在 0.25 s 产生打向 B 的电弧。
2. B 在 0.75 s 有一次非致死局部跳伤。一次推进至 1.0 s 时，先结算 B 的 0.75 s 跳伤，期间删除磁力。再分发 A 的 0.25 s 电弧。
3. 预期 A 的电弧使用 0.25 s 的磁力易伤因子 4.25。现有顺序使该乘区变成 1.0，破防时也可能缺少原磁力施加者。该数值仅表示护盾和 Overguard 的磁力乘区。[磁力与电击机制（10–18 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/docs/mechanics/zh/magnetic-electricity.md#L10-L18)

## 反例 B — 尚未施加的磁力提前生效

A 的电弧在 0.25 s 应命中没有磁力的 B。若一条群体传播路径先执行 0.80 s 的非致死命中并向 B 添加 10 层磁力，再提交 A 的电弧，现有层容器会保留这些到期时间大于 0.80 s 的层，导致 0.25 s 的护盾或 Overguard 伤害读到 4.25，预期为 1.0。病毒、腐蚀和目标防御池也应按各自的状态更新点检查。平面传播和空间落点的用例可从这里进入。[spread.rs（2244–2272 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/spread.rs#L2244-L2272) · [flight.rs（668–751 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/flight.rs#L668-L751)

## 本地 Rust 验证

复现用例为 [`audit_timeline_tl02_magnetic_expiry`](verification/timeline_probes.rs#L216)。从工作区根目录用以下命令运行。 [运行脚本](verification/run.ps1) · [环境说明](verification/README.md)

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\timeline-issues\verification\run.ps1 -Filter audit_timeline_tl02_magnetic_expiry
```

为 B 设置 10,000 Overguard 和 10 层在 0.60 s 到期的磁力。用正常异常施加函数排定 1.0 s 的毒素首跳，在 A 的待分发列表置入 0.25 s、基准伤害 20 的电击脉冲。一次推进到 1.25 s 时，B 的伤害记录提交顺序为 1.0 s、0.25 s，剩余 Overguard 为 9,974.5。先推进到 0.50 s 并分发再继续时，记录顺序变为 0.25 s、1.0 s，剩余 Overguard 为 9,909.5。两次最终状态相差 65，等于基准伤害 20 在 1.0 和 4.25 磁力乘区之间的差值。

## 建议修改方向

- 在事件时间序上提交状态变更，让减伤、目标池、世代、异常层与击杀窗口来自当前事件所在的时间点。把较早脉冲与其间的局部 DoT、武器命中一起纳入调度。
- 给实际状态提交点加单调性检查，在调试记录中保留事件时刻、接收者世代、各防御池和状态层数。对共享击杀窗口另设用例，检查实际归属和到期时间。[arcane.rs（266–279 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/arcane.rs#L266-L279)

## 开发者验收

- 用反例 A 比较一次推进和按 0.5 s 分窗推进。检查 A→B 的池变化或伤害分解中的磁力乘区，并检查 `last_disrupt_source` 的读取时机。
- 用反例 B 覆盖磁力，以及能影响对应伤害池的病毒或腐蚀。测试应明确哪次命中施加状态，并按记录 ID 和实际池变化验证先后。关闭随机和无关增益。
