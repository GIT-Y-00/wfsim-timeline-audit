# TL-07A 持续实体与目标 DoT 分批推进导致事件错序

核查版本为 [main · `6b3e0c6`](https://github.com/magenie33/wfsim/commit/6b3e0c6c3686c8ea3ec617f2558720a54fd17543)。建议优先级 P2。双席位的实体错序已在原引擎复现。单席位 3D Cloud 与邻居 DoT 的组合已核对源码路径。

## 现有程序逻辑

- `process_entities` 每次从指定 `turn.seat` 的实体里取严格早于 `until` 的最早事件。这个选择器对单个 seat 内的实体有序，其他 seat 和目标 DoT 由调用方在别处推进。[entities.rs（207–266 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/entities.rs#L207-L266)
- 主循环会提前安排符合条件的 Pile 或带近战缩放的 Cloud。它直接进入实体处理。普通出手前也有按边界推进实体的入口。Cloud 事件自身先推进主目标 DoT，但其 3D 伤害分支还会波及并清理其他目标。[run.rs（548–618 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/run.rs#L548-L618) · [ticks.rs（1448–1474 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/ticks.rs#L1448-L1474) · [entities.rs（324–371 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/entities.rs#L324-L371)
- 尾段先按 seat 顺序将各自实体推进到 `end`，再将主目标和邻居的 DoT 推进到同一边界。不同实体 owner 之间也可能因为分段推进而发生逆序提交。[run.rs（1460–1528 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/run.rs#L1460-L1528)

## 反例与预期

设主目标为 A，3D Cloud 可在 0.75 s 击杀非主目标 B。B 在 0.25 s 有一次已排期的电击，C 只处于 B 的电击范围内且不受 Cloud 直接伤害。战斗终点为 1.0 s，两个事件之间没有其他动作。

- 应有顺序是 B 在 0.25 s 自身跳伤并对 C 发出合法电弧，再处理 Cloud 对 B 的 0.75 s 致死伤害。
- 如果尾段先执行 0.75 s Cloud，则 B 在实体分支中死亡并清理状态。稍后推进邻居 DoT 时，旧 B 的 0.25 s tick 已消失，C 少受一次电击。选用非主目标 B 可以避开 Cloud 内对主目标的局部提前推进。
- 多席位变体可令 seat 0 的实体在 0.75 s 致死，seat 1 的实体在 0.25 s 非致死。两个实体都影响同一目标。尾段按 seat 0 到 seat 1 执行时，0.25 s 的事件可能用到 0.75 s 才重生的世代。

## 本地 Rust 验证

复现用例为 [`audit_timeline_tl07a_tail_entities`](verification/timeline_probes.rs#L381)。从工作区根目录用以下命令运行。 [运行脚本](verification/run.ps1) · [环境说明](verification/README.md)

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\timeline-issues\verification\run.ps1 -Filter audit_timeline_tl07a_tail_entities
```

通过正常双席位战斗入口各开一枪，给生命为 50 的即时重生目标造成两次 1 点直击。seat 0 留下一个在 0.75 s 命中 45 点伤害的 Cloud，seat 1 留下一个在 0.25 s 命中 10 点伤害的 Cloud。战斗在 1.0 s 结束，两次场地伤害均在尾段执行。

实测记录按提交顺序先出现 0.75 s 的 seat 0 Cloud，目标余 3 点生命。随后 0.25 s 的 seat 1 Cloud 造成击杀。按时间先提交 0.25 s 的伤害时，目标应剩 38 点生命，随后由 0.75 s 的 seat 0 Cloud 击杀。原引擎的击杀标志出现在错误的席位和时刻。

## 建议修改方向

- 让实体的下一到期时间与目标 DoT、投射物及武器动作一起参与选择。实体执行时仍从其 owner 取参数和运行时状态。
- 将尾段使用同一推进机制处理到 `end`。在实体提交伤害或触发后续效果前，先完成所有更早的有效事件。
- 保留实体 fuse、替换规则、单席位同刻顺序和近战等待行为。复查当前实体内推进主目标 DoT 的路径，让同一事件只有一个调度入口。

## 开发者验收

- 单 seat 测 3D Cloud 对邻居的致死和非致死组合。使用可触发伤害的 Pile 或 Orb 再覆盖一个独立实体类型，并断言实际到期时间、伤害、目标世代和 C 的电弧。
- 双 seat 测互换实体到期时刻，保持不同时间戳和固定随机输入。检查执行顺序与到期时间一致，实体归属及其增益仍来自正确的 seat。
