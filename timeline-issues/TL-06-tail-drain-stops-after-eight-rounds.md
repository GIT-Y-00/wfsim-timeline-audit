# TL-06 战斗尾段第八轮后可留下到期连锁

核查版本为 [main · `6b3e0c6`](https://github.com/magenie33/wfsim/commit/6b3e0c6c3686c8ea3ec617f2558720a54fd17543)。建议优先级 P2。固定八轮上限和缺少最后一次完整性检查均由源码确认。

## 现有程序逻辑

- 尾段先处理各 seat 的剩余实体，再最多执行八轮。每轮先处理主目标及邻居的 DoT 至 `end`，然后判断是否存在径向脉冲或 `AreaHit`，有待分发才执行一轮 `drain_area_procs`。[run.rs（1460–1528 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/run.rs#L1460-L1528) · [debuffs.rs（849–855 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/debuffs.rs#L849-L855)
- 即时范围伤害先被移入局部列表 `blows`。某个尸爆在处理 `blows` 时击杀另一个目标，子尸爆进入 body 的待分发列表，只能在后续轮次被取出。径向破防也能为下一轮新增已到期 DoT。[procs.rs（528–547 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/procs.rs#L528-L547) · [procs.rs（553–564 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/procs.rs#L553-L564) · [procs.rs（627–635 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/procs.rs#L627-L635)
- 第八次 drain 之后循环直接退出。该处没有再判定新增事件是否到期，也没有向结果报告尾段截断。[run.rs（1491–1547 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/run.rs#L1491-L1547)

## 反例与预期

构造一排脆弱目标 B0–B9，由 B0 在战斗结束前的一次 DoT 死亡引燃 Acid Shells。使用相邻目标中心间距 4 m 的平面阵型，使每次尸爆至多向前多到达一个目标，并确保相邻伤害能致死。固定没有后续武器输入、没有额外触发。

| 步骤 | 事件 |
| --- | --- |
| 进入尾段 | B0 的 DoT 死亡入队第一枚尸爆 |
| 第 1–8 轮 | 连锁依次触及 B1–B8。B8 的死亡再生成一枚尸爆 |
| 第 9 轮应发生 | B8 的尸爆命中 B9，B9 承受实际伤害。当前循环在此之前退出 |

优先断言 B9 是否受伤。立即重生可能让尸爆反向命中已处理过的位置，令总击杀数不适合作为唯一断言。4 m 间距适配当前平面 `Neighbours` 对中心距离约 6.25 m 的截断。该截断和尸爆数据内 10 m 半径存在差异，调整夹具距离或邻居索引实现时须重新确认相邻关系。[平面邻居索引（380–432 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/rules/space.rs#L380-L432) · [Acid Shells 参数（67–75 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/data/mods/shotgun/acid_shells.yaml#L67-L75)

## 本地 Rust 验证

复现用例为 [`audit_timeline_tl05_tl06_tail_chain`](verification/timeline_probes.rs#L316)。从工作区根目录用以下命令运行。 [运行脚本](verification/run.ps1) · [环境说明](verification/README.md)

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\timeline-issues\verification\run.ps1 -Filter audit_timeline_tl05_tl06_tail_chain
```

通过正常战斗入口运行上述 4 m 间距的十目标场景。B0–B9 均为 50 生命、零护甲、零护盾、零 Overguard 的即时重生目标。战斗长 1.5 s。单发 Impact 直击 B0 后，强制施加的 Toxin 在 1.0 s 击杀 B0。Acid Shells 设置为固定 450、最大生命比例 45%、半径 10 m。实测 B8 在 `taken.by_body()` 中有 295.3125 伤害，B9 为 0。该夹具还发生多次向后重新击杀，记录 B9 的伤害可直接定位第八轮之后的缺口。

## 建议修改方向

- 反复处理 `end` 前最早的有效事件，直到没有任何到期任务，包括 drain 派生的 DoT 和子尸爆。修正尸爆时间后按真实事件时间判断是否到期。
- 同刻连锁需要与重生和死亡触发规则一起确定终止条件。若保留资源预算，在预算用尽且还有到期事件时，用可观察的状态明确标记结果不完整，并记录未处理类型和数量。
- 去重使用明确的事件身份与规则。验收时记录第一枚尸爆、每级派生的目标和最后仍待处理的事件。

## 开发者验收

- 运行超过八轮且可终止的用例，使用末端目标实际伤害、待处理事件和统计来验证。再覆盖短链及恰好耗尽的边界。
- 单独构造同刻重复重生或其他零延迟循环，验证可以终止并报告截断。保留原回归测试对尾段邻居 DoT 结算的覆盖。[tests/formation_and_spread.rs（1749–1797 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/tests/formation_and_spread.rs#L1749-L1797)
