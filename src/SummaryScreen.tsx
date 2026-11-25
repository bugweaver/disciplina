import { formatDuration, formatWhen, reasonLabel } from "./format";
import type { SessionRecord } from "./types";

export function SummaryScreen({
  record,
  history,
  onSelect,
}: {
  record: SessionRecord | null;
  history: SessionRecord[];
  onSelect: (record: SessionRecord) => void;
}) {
  return (
    <div className="summary">
      <h2>{record ? "Итог сессии" : "История"}</h2>
      {record ? <RecordDetail record={record} /> : <p className="hint">Выберите сессию ниже.</p>}
      <section className="history">
        <h2>Прошлые сессии</h2>
        {history.length === 0 ? (
          <p className="hint">Пока пусто.</p>
        ) : (
          <div className="list">
            {history.map((item) => (
              <button
                key={`${item.startedAt}-${item.endedAt}`}
                type="button"
                className={record?.startedAt === item.startedAt ? "selected" : undefined}
                onClick={() => onSelect(item)}
              >
                <span className="item-title">
                  <span>{formatWhen(item.endedAt)}</span>
                  <span>{formatDuration(item.pureWorkMs)}</span>
                </span>
                <span className="muted">
                  {item.completedPomodoros} помидоров · {item.distractions.length} отвлечений
                </span>
              </button>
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
          <dt>Завершённые помидоры</dt>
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
