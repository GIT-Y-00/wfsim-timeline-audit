# TL-05 即时 Blast 与尸爆丢失实际发生时间

核查版本为 [main · `6b3e0c6`](https://github.com/magenie33/wfsim/commit/6b3e0c6c3686c8ea3ec617f2558720a54fd17543)。建议优先级 P1。已确认事件结构和所有三个生产点均未携带发生时间。

## 现有程序逻辑

- `AreaHit` 保存归属、伤害、半径、类型分配、衰减和派生 Xata 的参数。十层 Blast 立即爆炸、目标死亡时剩余 Blast 的爆炸和 Acid Shells 尸爆均写入该结构。`on_death` 没有死亡时间参数。[dot.rs（337–362 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/dot.rs#L337-L362) · [procs.rs（1187–1218 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/procs.rs#L1187-L1218) · [debuffs.rs（869–933 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/debuffs.rs#L869-L933)
- `drain_area_procs` 先提交所有带自己时间戳的 `RadialTick`，再提交 `AreaHit`。`AreaHit` 用 drain 调用方传入的 `at_now` 计算减伤、应用伤害、记账、统计击杀以及触发 Xata。子尸爆下一轮才被取出。[procs.rs（434–446 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/procs.rs#L434-L446) · [procs.rs（553–667 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/procs.rs#L553-L667)
- 尾段调用传入 `at_now = end`。伤害统计在记录写入前更新，`Record::push` 的窗口采用 `[from, to)`，正好位于 `to` 的记录会被排除。[run.rs（1491–1528 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/run.rs#L1491-L1528) · [ledger.rs（179–218 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/ledger.rs#L179-L218) · [record.rs（1027–1050 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/record.rs#L1027-L1050)

## 反例与预期

在尾段预置 A 在 0.25 s 被 DoT 击杀，A 的 Acid Shells 尸爆命中 B。B 持有 Overguard，磁力层在 0.60 s 过期，0.75 s 再收到另一宿主的电弧。取 `end = 1.0 s`，记录窗口为 `[0, 1.0)`。

| 检查项 | 应有结果 | 当前执行顺序 |
| --- | --- | --- |
| 对 B 的先后顺序 | 先结算 0.25 s 尸爆，再处理 0.75 s 电弧 | 先处理 0.75 s 电弧，最后在 1.0 s 结算尸爆 |
| 尸爆使用的状态 | 使用 0.25 s 的血池和磁力，尸爆致死则立即进入死亡处理 | 在 1.0 s 读到磁力已过期，也可能使用电弧更新过的血池和世代 |
| 记录与统计 | 0.25 s 的尸爆同时进入伤害统计和所选窗口记录 | 尸爆仍进入统计，但时间被标为 1.0 s，窗口将其排除 |

这个记录差异取决于窗口上界恰为战斗终点。可在排除记录容量和过滤因素后，用原始记录验证。

## 本地 Rust 验证

复现用例为 [`audit_timeline_tl05_tl06_tail_chain`](verification/timeline_probes.rs#L316)。从工作区根目录用以下命令运行。 [运行脚本](verification/run.ps1) · [环境说明](verification/README.md)

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\timeline-issues\verification\run.ps1 -Filter audit_timeline_tl05_tl06_tail_chain
```

通过正常战斗入口运行一发 10 基准伤害的 Impact 命中，强制施加 `dot_modified_base = 400` 的延迟 Toxin。目标生命为 50，活过直击，在 1.0 s 死亡并触发 Acid Shells，战斗于 1.5 s 结束。用相同种子、相同配置和充足的容量运行两次。记录上界为 2.0 s 时，所有尸爆伤害行均记为 1.5 s。记录上界为 1.5 s 时，尸爆伤害行消失，两次的战斗伤害统计完全相同。混合电弧、Blast 和 Xata 的变体仍需独立回归测试。

## 建议修改方向

- 给每个 `AreaHit` 传入真实触发时刻。十层 Blast 使用爆炸触发时间，死亡派生的 Blast 和 Acid Shells 使用死亡时间，子尸爆沿用自己的因果来源时刻。按需要携带父事件或死亡事件 ID。
- 将即时范围伤害与径向状态脉冲、宿主 tick 等放进同一时间顺序。减伤、目标状态、伤害统计、记录和 Xata 均使用同一事件时间。
- 在修正时间时覆盖三个生产点，保留 Blast 宿主伤害与邻居范围伤害的分工、线性衰减及现有归属规则。

## 开发者验收

- 分别为十层 Blast、死亡 Blast 与 Acid Shells 构造早于下一个电弧的即时范围伤害。检查事件的时间、提交顺序、B 的血池和状态乘区。
- 对尾段使用 `Record::window(0, end, ...)` 和充足记录容量。检查发生在 `end` 前的伤害进入窗口，验证记录与统计中该次范围伤害能够对应。
- 验证至少两级尸爆的时间和父事件关联。测试包含开启 Xata 且邻居存活的分支，检查派生伤害同刻执行。
