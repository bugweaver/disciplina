import { formatDuration, formatWhen, periodStart, pluralSessions, reasonLabel } from "./format";
import type { SessionRecord } from "./types";

const PERIODS = [
  { id: "week", label: "Эта неделя" },
  { id: "month", label: "Этот месяц" },
  { id: "year", label: "Этот год" },
] as const;

export function SummaryScreen({
  record,
  history,
  onSelect,
  onDeleteRecord,
  onDeletePeriod,
}: {
  record: SessionRecord | null;
  history: SessionRecord[];
  onSelect: (record: SessionRecord) => void;
  onDeleteRecord: (startedAt: string) => void;
  onDeletePeriod: (since: string) => void;
}) {
  return (
    <div className="summary">
      <h2>{record ? "Итог сессии" : "История"}</h2>
      {record ? <RecordDetail record={record} /> : <p className="hint">Выберите сессию ниже.</p>}
      <section className="history">
        <h2>Итоги</h2>
        <div className="periods">
          {PERIODS.map((period) => {
            const since = periodStart(period.id);
            const items = history.filter((item) => {
              const ended = Date.parse(item.endedAt);
              return Number.isFinite(ended) && ended >= Date.parse(since);
            });
            const sessions = items.reduce((sum, item) => sum + item.completedPomodoros, 0);
            const pureWorkMs = items.reduce((sum, item) => sum + item.pureWorkMs, 0);
            return (
              <div className="period-card" key={period.id}>
                <div className="item-title">
                  <span>{period.label}</span>
                  <span>{formatDuration(pureWorkMs)}</span>
                </div>
                <span className="muted">{pluralSessions(sessions)}</span>
                <button
                  className="btn"
                  type="button"
                  disabled={items.length === 0}
                  onClick={() => {
                    if (!window.confirm(`Удалить записи за период «${period.label}»?`)) return;
                    onDeletePeriod(since);
                  }}
                >
                  Удалить
                </button>
              </div>
            );
          })}
        </div>
      </section>
      <section className="history">
        <h2>Прошлые сессии</h2>
        {history.length === 0 ? (
          <p className="hint">Пока пусто.</p>
        ) : (
          <div className="list">
            {history.map((item) => (
              <div
                key={item.startedAt}
                className={
                  record?.startedAt === item.startedAt ? "history-item selected" : "history-item"
                }
              >
                <button type="button" className="history-open" onClick={() => onSelect(item)}>
                  <span className="item-title">
                    <span>{formatWhen(item.endedAt)}</span>
                    <span>{formatDuration(item.pureWorkMs)}</span>
                  </span>
                  <span className="muted">
                    {pluralSessions(item.completedPomodoros)} · {item.distractions.length}{" "}
                    отвлечений
                  </span>
                </button>
                <button
                  className="btn"
                  type="button"
                  onClick={() => onDeleteRecord(item.startedAt)}
                >
                  Удалить
                </button>
              </div>
            ))}
          </div>
        )}
      </section>
    </div>
  );
}

function RecordDetail({ record }: { record: SessionRecord }) {
  return (
    <>
      <p className="hint">
        {formatWhen(record.startedAt)} — {formatWhen(record.endedAt)}
      </p>
      <dl className="metrics">
        <div>
          <dt>Чистое время работы</dt>
          <dd>{formatDuration(record.pureWorkMs)}</dd>
        </div>
        <div>
          <dt>Время на паузе</dt>
          <dd>{formatDuration(record.pausedMs)}</dd>
        </div>
        <div>
          <dt>Время перерывов</dt>
          <dd>{formatDuration(record.breakMs)}</dd>
        </div>
        <div>
          <dt>Сессии</dt>
          <dd>{record.completedPomodoros}</dd>
        </div>
      </dl>
      <h2>Приложения</h2>
      {record.apps.length === 0 ? (
        <p className="hint">Отвлечений не было.</p>
      ) : (
        <ul className="list">
          {record.apps.map((app) => (
            <li key={app.app}>
              <div className="item-title">
                <span>{app.app}</span>
                <span>{formatDuration(app.durationMs)}</span>
              </div>
              <span className="muted">{app.count} раз</span>
            </li>
          ))}
        </ul>
      )}
      <h2>Отвлечения</h2>
      {record.distractions.length === 0 ? (
        <p className="hint">Отвлечений не было.</p>
      ) : (
        <ul className="list">
          {record.distractions.map((item, index) => (
            <li key={`${item.app}-${index}`}>
              <div className="item-title">
                <span>{item.app}</span>
                <span>{formatDuration(item.durationMs)}</span>
              </div>
              <span className="muted">
                {reasonLabel(item.reason)}
                {item.title ? ` · ${item.title}` : ""}
              </span>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}
