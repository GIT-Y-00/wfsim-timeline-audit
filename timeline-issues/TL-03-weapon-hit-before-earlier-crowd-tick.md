# TL-03 武器命中可抢在更早的邻居 DoT 前提交

核查版本为 [main · `6b3e0c6`](https://github.com/magenie33/wfsim/commit/6b3e0c6c3686c8ea3ec617f2558720a54fd17543)。建议优先级 P1。平面链射已在原引擎复现，飞行落点、3D 传播及定时近战已核对源码路径。

## 现有程序逻辑

战斗主循环选择下一席位攻击时间和投射物落点，并对部分持续实体作提前调度。目标 DoT 的最早时刻没有参加这一步选择。[run.rs（520–618 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/run.rs#L520-L618)

| 入口 | 命中前后的处理顺序 |
| --- | --- |
| 常规攻击 | 先将主目标推进到 `t + 1e-9`。主目标有待分发范围事件时才在这里调用 drain。[run.rs（950–980 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/run.rs#L950-L980) |
| 定时近战 | 命中前先推进主目标并检查其范围事件，随后推进当前 seat 的实体。[run.rs（817–842 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/run.rs#L817-L842) |
| 飞行落点 | 先推进主目标，满足条件时再推进直接落点目标。其他可能被链射或径向伤害波及的目标没有在此推进。[run.rs（635–680 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/run.rs#L635-L680) |
| 空间命中 | 先提交链射、传播和 echo 等，再在最后一个空间落点推进邻居，并分发范围事件。[flight.rs（668–751 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/flight.rs#L668-L751) · [flight.rs（772–787 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/flight.rs#L772-L787) |
| 平面传播 | 传播可以直接提交伤害和死亡。邻居 DoT 在传播和 echo 后才推进。[spread.rs（429–500 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/spread.rs#L429-L500) · [spread.rs（648–685 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/spread.rs#L648-L685) · [spread.rs（2263–2272 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/spread.rs#L2263-L2272) |

## 反例与预期

设 A 为主目标或直接落点，B 只在链射或溅射范围内。B 有一个 0.70 s 的既有电击 tick，血量不足以撑过该 tick。电击范围内另放 C，避免 C 被测试的武器直接命中。0.80 s 的武器命中也足以击杀 B。使用普通立即重生目标。

- 应有顺序是 0.70 s 的 tick 结算并发出该次电弧，随后 B 死亡。0.80 s 的武器命中面对 B 的新世代，并按其当时血量独立结算。
- 上述后置推进路径可能先以 0.80 s 命中击杀旧 B。死亡清理删除了 0.70 s 的电击，C 少一次合法伤害，击杀的时间、归属或次数随之改变。
- 非致死变体可让 0.80 s 的命中为 B 添加病毒，0.70 s 的电击命中 B 的生命池。若旧 tick 后结算，其伤害可能提前享受病毒乘区。该变体应固定状态触发，确保记录说明层来自 0.80 s 的那次命中。

## 本地 Rust 验证

复现用例为 [`audit_timeline_tl03_planar_chain`](verification/timeline_probes.rs#L232)。从工作区根目录用以下命令运行。 [运行脚本](verification/run.ps1) · [环境说明](verification/README.md)

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\timeline-issues\verification\run.ps1 -Filter audit_timeline_tl03_planar_chain
```

通过正常战斗入口运行一个平面单跳链射。B 位于主目标侧面 2 m，生命为 50，立即重生且无护甲。链射对 B 的实测伤害为 37.5，第一发同时强制施加延迟 Toxin。无暴击和随机异常，战斗长 1.5 s。

| 武器节奏 | B 的实际伤害记录 |
| --- | --- |
| 仅在 0 s 开火 | 0 s 链射，1.0 s Toxin 击杀 |
| 在 0 s 和 1.25 s 开火 | 0 s 链射，1.25 s 链射击杀。1.0 s 的 Toxin 消失 |

两次各有一次击杀。击杀时刻和来源改变，单看击杀总数会漏掉该问题。

## 建议修改方向

- 在任何命中及其派生落点、链射或溅射提交前，把全场严格早于该命中的因果事件结算完毕。也可令武器命中与 DoT 一起由全场最早事件选择器调度。
- 明确同刻 tick、命中、派生传播的优先级，并让立即命中、飞行、定时近战使用一致的时间窗边界。现有 `t + 1e-9` 应与该规则一起审查。
- 保留直接落点和链射等路径现有的几何选择与来源归属。调度顺序改变后，拿旧队列中的提前结束路径和弹药耗尽场景补测。

## 开发者验收

- 分别跑平面传播、3D 链射或范围扩散、飞行落点和定时近战。选择一个未在前置局部推进名单里的 B，用命中几何和原始记录确认夹具确实走到所选路径。
- 就着致死和加状态两个变体，检查实际伤害提交、B 的世代与血池、C 的电弧以及击杀归属。记录时刻换序后仍须核对状态变化。
