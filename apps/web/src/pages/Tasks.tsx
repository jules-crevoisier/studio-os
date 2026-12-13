import { Check, Columns3, CornerDownRight, List, Plus, Trash2, Workflow, X } from 'lucide-react'
import { useCallback, useEffect, useMemo, useState } from 'react'
import { api, type Client, type Me, type Member, type ProcessTask, type Task, type TaskInput, type TaskStatus } from '../api'
import { Pastille } from '../components/PhaseBar'
import { navigate } from '../router'

type Filter = 'all' | 'todo' | 'done' | 'mine'
const COLS: { id: TaskStatus; label: string }[] = [
  { id: 'todo', label: 'À faire' }, { id: 'doing', label: 'En cours' }, { id: 'done', label: 'Terminé' },
]
const today = () => new Date().toISOString().slice(0, 10)
const fmt = (d: string) => new Date(d + 'T00:00:00').toLocaleDateString('fr-FR', { day: 'numeric', month: 'short' })
const input = (t: Task): TaskInput => ({ title: t.title, notes: t.notes, status: t.status, due_date: t.due_date, client_id: t.client_id, project_id: t.project_id, parent_id: t.parent_id, assignee_id: t.assignee_id })

export function TasksPage({ me, studioId, clients, clientId, openTask }: { me: Me; studioId: string; clients: Client[]; clientId?: string; openTask?: string }) {
  const [tasks, setTasks] = useState<Task[]>([])
  const [process, setProcess] = useState<ProcessTask[]>([])
  const [members, setMembers] = useState<Member[]>([])
  const [filter, setFilter] = useState<Filter>('todo')
  const [view, setView] = useState<'list' | 'board'>('list')
  const [open, setOpen] = useState<string | null>(openTask ?? null)
  const [title, setTitle] = useState('')
  const [drag, setDrag] = useState<string | null>(null)

  const reload = useCallback(() => api.tasks(studioId, clientId).then((r) => { setTasks(r.tasks); setProcess(r.process) }), [studioId, clientId])
  useEffect(() => { reload(); api.members(studioId).then(setMembers) }, [reload, studioId])

  const top = tasks.filter((t) => !t.parent_id)
  const subs = (id: string) => tasks.filter((t) => t.parent_id === id)
  const shown = useMemo(() => top.filter((t) =>
    filter === 'all' ? true : filter === 'done' ? t.status === 'done' : filter === 'mine' ? t.assignee_id === me.id && t.status !== 'done' : t.status !== 'done'), [top, filter, me.id])

  const save = (t: Task, patch: Partial<TaskInput>) => {
    const next = { ...t, ...patch }
    setTasks((all) => all.map((x) => (x.id === t.id ? { ...x, ...patch } as Task : x)))
    return api.updateTask(studioId, t.id, { ...input(t), ...patch }).then((n) => setTasks((all) => all.map((x) => (x.id === n.id ? n : x))), () => { reload(); return next })
  }
  const add = (e: React.FormEvent) => {
    e.preventDefault()
    if (!title.trim()) return
    api.createTask(studioId, { title, client_id: clientId ?? null }).then((t) => { setTasks((a) => [...a, t]); setTitle('') })
  }
  const completeStep = (p: ProcessTask) => api.setStep(studioId, p.project_id, p.step_key, 'done').then(reload)
  const client = (id: string | null) => clients.find((c) => c.id === id)
  const current = tasks.find((t) => t.id === open)

  return (
    <div className="tasks-page">
      <div className="tasks-bar">
        <div className="segmented">
          {([['all', 'Toutes'], ['todo', 'À faire'], ['done', 'Terminées'], ['mine', 'Les miennes']] as const).map(([k, l]) => (
            <button key={k} className={filter === k ? 'on' : ''} onClick={() => setFilter(k)}>{l}</button>
          ))}
        </div>
        <span className="grow" />
        <div className="segmented">
          <button className={view === 'list' ? 'on' : ''} onClick={() => setView('list')} title="Liste"><List size={13} /></button>
          <button className={view === 'board' ? 'on' : ''} onClick={() => setView('board')} title="Colonnes"><Columns3 size={13} /></button>
        </div>
      </div>

      <form className="task-add card" onSubmit={add}>
        <Plus size={14} className="faint" />
        <input placeholder="Nouvelle tâche, puis Entrée" value={title} onChange={(e) => setTitle(e.target.value)} />
      </form>

      {process.length > 0 && filter !== 'done' && (
        <div className="card task-table" style={{ marginBottom: 14 }}>
          <div className="task-group"><Workflow size={12} />Étapes de process à votre charge</div>
          {process.map((p) => {
            const c = client(p.client_id)
            return (
              <div key={p.project_id + p.step_key} className="task-row">
                <button className="check" onClick={() => completeStep(p)} title="Marquer l'étape terminée" />
                <span className="t">{p.title}<small className="faint"> · {p.project_name}, {p.stage}</small></span>
                {c && <button className="task-client" onClick={() => navigate(`/clients/${c.id}`)}><Pastille name={c.name} color={c.color} size={16} />{c.name}</button>}
                <span className="due" />
                <span className="badge amber">Process</span>
              </div>
            )
          })}
        </div>
      )}

      {view === 'list' ? (
        <div className="card task-table">
          <div className="task-head"><span /><span>Tâche</span><span>Client</span><span>Échéance</span><span>Assignée à</span></div>
          {shown.length === 0 && <div className="task-row faint">Rien ici. Profitez-en.</div>}
          {shown.map((t) => (
            <div key={t.id}>
              <TaskRow t={t} client={client(t.client_id)} member={members.find((m) => m.id === t.assignee_id)} onToggle={() => save(t, { status: t.status === 'done' ? 'todo' : 'done' })} onOpen={() => setOpen(t.id)} />
              {subs(t.id).map((s) => (
                <TaskRow key={s.id} t={s} sub onToggle={() => save(s, { status: s.status === 'done' ? 'todo' : 'done' })} onOpen={() => setOpen(s.id)} />
              ))}
            </div>
          ))}
        </div>
      ) : (
        <div className="kanban">
          {COLS.map((col) => {
            const items = top.filter((t) => t.status === col.id && (filter !== 'mine' || t.assignee_id === me.id))
            return (
              <div key={col.id} className={`kanban-col ${drag ? 'droppable' : ''}`} onDragOver={(e) => e.preventDefault()} onDrop={() => { const t = tasks.find((x) => x.id === drag); if (t && t.status !== col.id) save(t, { status: col.id }); setDrag(null) }}>
                <div className="kanban-head">{col.label}<span className="faint">{items.length}</span></div>
                {items.map((t) => {
                  const c = client(t.client_id)
                  const late = t.due_date && t.status !== 'done' && t.due_date < today()
                  return (
                    <div key={t.id} className="card kanban-card" draggable onDragStart={() => setDrag(t.id)} onDragEnd={() => setDrag(null)} onClick={() => setOpen(t.id)}>
                      <span>{t.title}</span>
                      <div className="kanban-meta">
                        {c && <Pastille name={c.name} color={c.color} size={14} />}
                        {t.due_date && <span className={late ? 'late' : ''}>{fmt(t.due_date)}</span>}
                        {subs(t.id).length > 0 && <span><CornerDownRight size={10} />{subs(t.id).filter((x) => x.status === 'done').length}/{subs(t.id).length}</span>}
                      </div>
                    </div>
                  )
                })}
              </div>
            )
          })}
        </div>
      )}

      {current && (
        <TaskDrawer
          key={current.id}
          t={current}
          subs={subs(current.id)}
          clients={clients}
          members={members}
          onSave={(p) => save(current, p)}
          onClose={() => setOpen(null)}
          onDelete={() => api.deleteTask(studioId, current.id).then(() => { setOpen(null); reload() })}
          onAddSub={(title) => api.createTask(studioId, { title, parent_id: current.id, client_id: current.client_id }).then((t) => setTasks((a) => [...a, t]))}
          onToggleSub={(s) => save(s, { status: s.status === 'done' ? 'todo' : 'done' })}
        />
      )}
    </div>
  )
}

function TaskRow({ t, client, member, sub, onToggle, onOpen }: { t: Task; client?: Client; member?: Member; sub?: boolean; onToggle: () => void; onOpen: () => void }) {
  const late = t.due_date && t.status !== 'done' && t.due_date < today()
  return (
    <div className={`task-row ${t.status} ${sub ? 'sub' : ''}`} onClick={onOpen}>
      <button className={`check ${t.status === 'done' ? 'on' : ''}`} onClick={(e) => { e.stopPropagation(); onToggle() }}>{t.status === 'done' && <Check size={11} strokeWidth={3} />}</button>
      <span className="t">{sub && <span className="faint">↳ </span>}{t.title}{t.status === 'doing' && <span className="badge blue" style={{ marginLeft: 8 }}>En cours</span>}</span>
      <span>{client && <span className="task-client"><Pastille name={client.name} color={client.color} size={16} />{client.name}</span>}</span>
      <span className={`due ${late ? 'late' : ''}`}>{t.due_date ? fmt(t.due_date) : ''}</span>
      <span className="faint small">{member?.name ?? ''}</span>
    </div>
  )
}

function TaskDrawer({ t, subs, clients, members, onSave, onClose, onDelete, onAddSub, onToggleSub }: {
  t: Task; subs: Task[]; clients: Client[]; members: Member[]
  onSave: (p: Partial<TaskInput>) => void; onClose: () => void; onDelete: () => void
  onAddSub: (title: string) => void; onToggleSub: (s: Task) => void
}) {
  const [title, setTitle] = useState(t.title)
  const [notes, setNotes] = useState(t.notes)
  const [sub, setSub] = useState('')
  return (
    <aside className="drawer">
      <header>
        <span className="faint small">Tâche</span>
        <span className="grow" />
        <button className="icon-btn" onClick={() => { if (confirm('Supprimer cette tâche ?')) onDelete() }} title="Supprimer"><Trash2 size={14} /></button>
        <button className="icon-btn" onClick={onClose}><X size={14} /></button>
      </header>
      <textarea className="drawer-title" rows={2} value={title} onChange={(e) => setTitle(e.target.value)} onBlur={() => title.trim() && title !== t.title && onSave({ title })} />
      <div className="drawer-fields">
        <label><span>Statut</span>
          <select className="select" value={t.status} onChange={(e) => onSave({ status: e.target.value as TaskStatus })}>
            {COLS.map((c) => <option key={c.id} value={c.id}>{c.label}</option>)}
          </select>
        </label>
        <label><span>Échéance</span><input className="input" type="date" value={t.due_date ?? ''} onChange={(e) => onSave({ due_date: e.target.value || null })} /></label>
        <label><span>Client</span>
          <select className="select" value={t.client_id ?? ''} onChange={(e) => onSave({ client_id: e.target.value || null, project_id: null })}>
            <option value="">Studio (interne)</option>
            {clients.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
          </select>
        </label>
        <label><span>Assignée à</span>
          <select className="select" value={t.assignee_id ?? ''} onChange={(e) => onSave({ assignee_id: e.target.value || null })}>
            <option value="">Personne</option>
            {members.map((m) => <option key={m.id} value={m.id}>{m.name}</option>)}
          </select>
        </label>
      </div>
      <label className="field"><span className="faint small">Notes</span>
        <textarea className="textarea" rows={5} value={notes} placeholder="Détails, liens, contexte…" onChange={(e) => setNotes(e.target.value)} onBlur={() => notes !== t.notes && onSave({ notes })} />
      </label>
      {!t.parent_id && (
        <div className="field">
          <span className="faint small">Sous-tâches</span>
          {subs.map((s) => (
            <div key={s.id} className={`task-row sub ${s.status}`} style={{ paddingLeft: 0 }}>
              <button className={`check ${s.status === 'done' ? 'on' : ''}`} onClick={() => onToggleSub(s)}>{s.status === 'done' && <Check size={11} strokeWidth={3} />}</button>
              <span className="t">↳ {s.title}</span>
            </div>
          ))}
          <form onSubmit={(e) => { e.preventDefault(); if (sub.trim()) { onAddSub(sub); setSub('') } }}>
            <input className="input" placeholder="Ajouter une sous-tâche" value={sub} onChange={(e) => setSub(e.target.value)} />
          </form>
        </div>
      )}
    </aside>
  )
}
