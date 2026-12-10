import { useState, type FormEvent } from "react";
import type { Task, TaskScope } from "./types";

export function TaskPanel({
  sessionTasks,
  dayTasks,
  onAdd,
  onToggle,
  onDelete,
}: {
  sessionTasks: Task[];
  dayTasks: Task[];
  onAdd: (scope: TaskScope, text: string) => Promise<void>;
  onToggle: (id: string, done: boolean) => void;
  onDelete: (id: string) => void;
}) {
  return (
    <section className="tasks" aria-label="Задачи">
      <TaskGroup
        title="Задачи сессии"
        hint="Невыполненные переходят на следующую сессию"
        tasks={sessionTasks}
        scope="session"
        placeholder="Задача на эту сессию"
        onAdd={onAdd}
        onToggle={onToggle}
        onDelete={onDelete}
      />
      <TaskGroup
        title="На день"
        hint="На весь день, без привязки к сессии"
        tasks={dayTasks}
        scope="day"
        placeholder="Задача на день"
        onAdd={onAdd}
        onToggle={onToggle}
        onDelete={onDelete}
      />
    </section>
  );
}

function TaskGroup({
  title,
  hint,
  tasks,
  scope,
  placeholder,
  onAdd,
  onToggle,
  onDelete,
}: {
  title: string;
  hint: string;
  tasks: Task[];
  scope: TaskScope;
  placeholder: string;
  onAdd: (scope: TaskScope, text: string) => Promise<void>;
  onToggle: (id: string, done: boolean) => void;
  onDelete: (id: string) => void;
}) {
  const [draft, setDraft] = useState("");
  const [pending, setPending] = useState(false);

  async function onSubmit(event: FormEvent) {
    event.preventDefault();
    const text = draft.trim();
    if (!text || pending) return;
    setPending(true);
    try {
      await onAdd(scope, text);
      setDraft("");
    } catch {
      // The screen already shows the error.
    } finally {
      setPending(false);
    }
  }

  return (
    <div className="task-group">
      <h2>{title}</h2>
      <p className="hint">{hint}</p>
      {tasks.length > 0 && (
        <ul className="task-list">
          {tasks.map((task) => (
            <li key={task.id} className={task.done ? "task done" : "task"}>
              <label className="task-row">
                <input
                  type="checkbox"
                  checked={task.done}
                  onChange={(event) => onToggle(task.id, event.target.checked)}
                />
                <span className="box" aria-hidden="true" />
                <span className="task-text">{task.text}</span>
              </label>
              <button type="button" className="task-remove" onClick={() => onDelete(task.id)}>
                Удалить
              </button>
            </li>
          ))}
        </ul>
      )}
      <form className="task-add" onSubmit={(event) => void onSubmit(event)}>
        <input
          value={draft}
          onChange={(event) => setDraft(event.target.value)}
          placeholder={placeholder}
          aria-label={placeholder}
          maxLength={200}
          autoComplete="off"
          disabled={pending}
        />
        <button className="btn" type="submit" disabled={pending}>
          Добавить
        </button>
      </form>
    </div>
  );
}
