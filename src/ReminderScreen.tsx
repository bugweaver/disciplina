import { formatClock } from "./format";
import type { SessionSnapshot } from "./types";

export function ReminderScreen({ snap }: { snap: SessionSnapshot | null }) {
  const idle = snap?.pause === "idle";
  const appName = snap?.pauseApp || "приложение из чёрного списка";
  return (
    <div className="reminder">
      <p className="eyebrow">Дисциплина</p>
      <h1>Вернись к задаче</h1>
      <p>{idle ? "Нет активности — таймер на паузе" : `Открыто: ${appName}`}</p>
      {!idle && snap?.pauseTitle && <p className="muted">{snap.pauseTitle}</p>}
      <p className="muted">
        Таймер на паузе
        {snap ? ` · осталось ${formatClock(snap.remainingMs)}` : ""}
      </p>
    </div>
  );
}
