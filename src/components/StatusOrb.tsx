import { ShieldCheck, ShieldOff } from "lucide-react";

export function StatusOrb({ active, size = 168 }: { active: boolean; size?: number }) {
  const ring = size + 46;
  return (
    <div className="relative grid place-items-center" style={{ width: ring, height: ring }}>
      <div
        className={`absolute rounded-full border ${
          active ? "animate-pulse-ring border-accent-400/35" : "border-slate-600/25"
        }`}
        style={{ width: size + 26, height: size + 26 }}
      />
      <div
        className={`absolute rounded-full border ${
          active ? "border-accent-400/20" : "border-slate-600/15"
        }`}
        style={{ width: size + 44, height: size + 44 }}
      />
      <div
        className={`relative grid place-items-center rounded-full transition-all duration-500 ${
          active
            ? "bg-accent-400/10 shadow-glow"
            : "bg-slate-800/30"
        }`}
        style={{ width: size, height: size }}
      >
        <div
          className={`absolute inset-3 rounded-full border ${
            active ? "border-accent-400/30" : "border-slate-500/20"
          }`}
        />
        {active ? (
          <ShieldCheck className="h-16 w-16 text-accent-300" strokeWidth={1.4} />
        ) : (
          <ShieldOff className="h-16 w-16 text-slate-500" strokeWidth={1.4} />
        )}
      </div>
    </div>
  );
}
