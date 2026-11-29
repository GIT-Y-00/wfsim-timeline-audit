# WFSim 群体战斗时间线审计

本仓库收录 9 份开发者核查文档和 8 个 Rust 复现用例。审计基准为 WFSim 提交 `6b3e0c6`。每份文档给出现有逻辑、反例、实测结果、修改方向和验收要点。 [WFSim 基准提交](https://github.com/magenie33/wfsim/commit/6b3e0c6c3686c8ea3ec617f2558720a54fd17543)

## 问题文档

- [TL-01 宿主死亡后仍发出旧世代电弧](timeline-issues/TL-01-electricity-after-host-death.md)
- [TL-02 范围伤害读取未来状态](timeline-issues/TL-02-radial-damage-reads-future-state.md)
- [TL-03 武器命中抢在更早的邻居 DoT 前结算](timeline-issues/TL-03-weapon-hit-before-earlier-crowd-tick.md)
- [TL-04 磁力破防触发的电击首跳丢失](timeline-issues/TL-04-magnetic-break-first-electric-tick.md)
- [TL-05 即时 Blast 与尸爆丢失实际发生时间](timeline-issues/TL-05-immediate-area-hit-loses-timestamp.md)
- [TL-06 战斗尾段八轮上限截断连锁](timeline-issues/TL-06-tail-drain-stops-after-eight-rounds.md)
- [TL-07A 持续实体与目标 DoT 分批推进导致错序](timeline-issues/TL-07A-entity-and-dot-event-order.md)
- [TL-07B 其他行动者的 DoT 使用错误的尾段增益](timeline-issues/TL-07B-dot-uses-wrong-combatant-context.md)
- [TL-08 立即重生后的尸爆去重依赖结算窗口](timeline-issues/TL-08-respawn-and-corpse-explosion-deduplication.md)

## 运行复现

在 Windows 上准备 Git、mise 和 MSVC 链接器，然后从本仓库根目录运行以下命令。脚本会为基准提交建立独立验证检出，并通过仓库配置使用 Rust 1.97.1。 [复现说明与单项测试索引](timeline-issues/verification/README.md)

```powershell
git clone https://github.com/magenie33/wfsim.git wfsim
powershell -NoProfile -ExecutionPolicy Bypass -File .\timeline-issues\verification\run.ps1
```

默认用例断言基准提交上观察到的行为。TL-01 另外提供一条用于检验修复结果的回归断言，在基准提交上会失败。 [运行脚本](timeline-issues/verification/run.ps1) · [TL-01 测试](timeline-issues/verification/electricity_window.rs) · [其余 Rust 测试](timeline-issues/verification/timeline_probes.rs)
