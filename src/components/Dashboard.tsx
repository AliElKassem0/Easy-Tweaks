import { useEffect, useState } from "react";
import { motion } from "motion/react";
import { call } from "../api";
import type { LiveStats, SystemInfo, TweakSummary } from "../types";
import { AnimatedNumber, PowerRing, RadialGauge, Sparkline } from "./Gauges";
import { ChipIcon, ThreadsIcon, WindowsIcon } from "./Icons";
import { cardIn } from "../anim";
import { SafetyNet } from "./SafetyNet";

const GB = 1024 ** 3; // what Task Manager calls a GB
const HISTORY = 60; // seconds of CPU history in the chart

export function Dashboard() {
  const [live, setLive] = useState<LiveStats | null>(null);
  const [info, setInfo] = useState<SystemInfo | null>(null);
  const [summary, setSummary] = useState<TweakSummary | null>(null);
  const [history, setHistory] = useState<number[]>([]); // CPU %, oldest first

  useEffect(() => {
    call<SystemInfo>("system_info").then(setInfo);
    call<TweakSummary>("tweak_summary").then(setSummary);

    // Ask Rust for fresh numbers every second. The chart keeps the last 60
    // (slice(-HISTORY) drops the oldest). Only the frontend remembers them,
    // so the history starts empty each time you open the Dashboard.
    const update = () =>
      // Window minimized or hidden: skip this round, nobody is looking
      !document.hidden &&
      call<LiveStats>("live_stats").then((s) => {
        setLive(s);
        setHistory((h) => [...h, s.cpu_usage].slice(-HISTORY));
      });
    update();
    const timer = setInterval(update, 1000);
    // Runs when you leave the Dashboard: stop polling, or it would keep going in the background
    return () => clearInterval(timer);
  }, []);

  if (!live) return <p className="loading">Loading…</p>;

  const ramPercent = (live.ram_used / live.ram_total) * 100;
  const peak = Math.max(...history);
  const avg = history.reduce((a, b) => a + b, 0) / history.length;

  return (
    <motion.div className="dash" initial="hidden" animate="show" variants={{ show: { transition: { staggerChildren: 0.08 } } }}>
      <motion.div className="panel tile" variants={cardIn}>
        <div className="tile-label">CPU usage</div>
        <RadialGauge percent={live.cpu_usage} label="CPU usage">
          <div className="big-num"><AnimatedNumber value={live.cpu_usage} /><small>%</small></div>
          <div className="tile-sub">all cores</div>
        </RadialGauge>
      </motion.div>

      <motion.div className="panel tile" variants={cardIn}>
        <div className="tile-label">Memory in use</div>
        <RadialGauge percent={ramPercent} label="Memory in use">
          <div className="big-num"><AnimatedNumber value={live.ram_used / GB} decimals={1} /><small>GB</small></div>
          <div className="tile-sub">of {(live.ram_total / GB).toFixed(0)} GB · {Math.round(ramPercent)}%</div>
        </RadialGauge>
      </motion.div>

      <motion.div className="panel tile" variants={cardIn}>
        <div className="tile-label">Active tweaks</div>
        {summary && (
          <PowerRing value={summary.applied} total={summary.total} size={132}>
            <div className="big-num"><AnimatedNumber value={summary.applied} /></div>
            <div className="tile-sub">of {summary.total}</div>
          </PowerRing>
        )}
        <div className="tile-foot">applied by Easy Tweaks</div>
      </motion.div>

      <motion.div className="panel history" variants={cardIn}>
        <div className="history-head">
          <div className="tile-label">CPU · last {HISTORY} s</div>
          <div className="history-stats">
            <span>avg <b>{Math.round(avg)}%</b></span>
            <span>peak <b>{Math.round(peak)}%</b></span>
          </div>
        </div>
        <Sparkline samples={history} max={HISTORY} />
        {info && (
          <div className="sysinfo">
            <span><ChipIcon /> {info.cpu_name}</span>
            <span><ThreadsIcon /> {info.cpu_threads} threads</span>
            <span><WindowsIcon /> {info.os}</span>
          </div>
        )}
      </motion.div>

      <SafetyNet />
    </motion.div>
  );
}
