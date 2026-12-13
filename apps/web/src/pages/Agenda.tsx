import { CalendarDays, ChevronLeft, ChevronRight, Link2, Plus, Trash2, X } from 'lucide-react'
import { useCallback, useEffect, useMemo, useState } from 'react'
import { api, type CalEvent, type Client, type EventInput, type Marker, type ProjectSummary } from '../api'
import { Pastille } from '../components/PhaseBar'
import { navigate } from '../router'

type View = 'week' | 'month' | 'timeline'
const HOURS = Array.from({ length: 13 }, (_, i) => i + 8) // 8 h → 20 h
const HOUR_PX = 44
const KIND: Record<CalEvent['kind'], string> = { call: 'Appel', deadline: 'Échéance', milestone: 'Jalon', other: 'Autre' }

const iso = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
const addDays = (d: Date, n: number) => { const x = new Date(d); x.setDate(x.getDate() + n); return x }
const startOfWeek = (d: Date) => { const x = new Date(d.getFullYear(), d.getMonth(), d.getDate()); x.setDate(x.getDate() - ((x.getDay() + 6) % 7)); return x }
const sameDay = (a: Date, b: Date) => iso(a) === iso(b)
const hm = (d: Date) => d.toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })

type Draft = Partial<CalEvent> & { day: string; time: string; duration: number }

export function AgendaPage({ studioId, clients, projects }: { studioId: string; clients: Client[]; projects: ProjectSummary[] }) {
  const [view, setView] = useState<View>('week')
  const [cursor, setCursor] = useState(() => new Date())
  const [events, setEvents] = useState<CalEvent[]>([])
  const [markers, setMarkers] = useState<Marker[]>([])
  const [draft, setDraft] = useState<Draft | null>(null)
  const [copied, setCopied] = useState(false)

  const range = useMemo(() => {
    if (view === 'week') { const s = startOfWeek(cursor); return { from: s, to: addDays(s, 6) } }
    const first = new Date(cursor.getFullYear(), cursor.getMonth(), 1)
    const s = startOfWeek(first)
    return { from: s, to: addDays(s, 41) }
  }, [view, cursor])
  const reload = useCallback(() => api.agenda(studioId, iso(range.from), iso(range.to)).then((r) => { setEvents(r.events); setMarkers(r.markers) }), [studioId, range])
  useEffect(() => { if (view !== 'timeline') reload() }, [reload, view])

  const shift = (n: number) => setCursor(view === 'week' ? addDays(cursor, 7 * n) : new Date(cursor.getFullYear(), cursor.getMonth() + n, 1))
  const label = view === 'week'
    ? `${range.from.toLocaleDateString('fr-FR', { day: 'numeric', month: 'short' })} – ${range.to.toLocaleDateString('fr-FR', { day: 'numeric', month: 'short', year: 'numeric' })}`
    : cursor.toLocaleDateString('fr-FR', { month: 'long', year: 'numeric' })
  const client = (id: string | null) => clients.find((c) => c.id === id)
  const newAt = (day: Date, hour = 10, kind: CalEvent['kind'] = 'call') => setDraft({ day: iso(day), time: `${String(hour).padStart(2, '0')}:00`, duration: 60, kind, title: '', client_id: null, all_day: kind !== 'call' })
  const edit = (e: CalEvent) => {
    const s = new Date(e.starts_at)
    setDraft({ ...e, day: iso(s), time: hm(s), duration: Math.max(15, Math.round((+new Date(e.ends_at) - +s) / 60000)) })
  }

  return (
    <div className="agenda">
      <div className="agenda-bar">
        <button className="btn sm" onClick={() => setCursor(new Date())}>Aujourd'hui</button>
        {view !== 'timeline' && <>
          <button className="icon-btn" onClick={() => shift(-1)}><ChevronLeft size={15} /></button>
          <button className="icon-btn" onClick={() => shift(1)}><ChevronRight size={15} /></button>
          <strong className="agenda-label">{label}</strong>
        </>}
        <span className="grow" />
        <div className="segmented">
          {([['week', 'Semaine'], ['month', 'Mois'], ['timeline', 'Timeline']] as const).map(([k, l]) => <button key={k} className={view === k ? 'on' : ''} onClick={() => setView(k)}>{l}</button>)}
        </div>
        <button className="btn sm" title="S'abonner depuis Google Agenda, Apple Calendrier ou Outlook" onClick={() => api.icalLink(studioId).then((r) => { navigator.clipboard.writeText(location.origin + r.path); setCopied(true); setTimeout(() => setCopied(false), 2000) })}>
          <Link2 size={12} />{copied ? 'Lien iCal copié' : 'Lien iCal'}
        </button>
        <button className="btn primary sm" onClick={() => newAt(new Date())}><Plus size={13} />Événement</button>
      </div>

      {view === 'week' && (
        <div className="week">
          <div className="week-head">
            <span />
            {Array.from({ length: 7 }, (_, i) => addDays(range.from, i)).map((d) => (
              <div key={iso(d)} className={sameDay(d, new Date()) ? 'today' : ''}>
                <small>{d.toLocaleDateString('fr-FR', { weekday: 'short' })}</small><strong>{d.getDate()}</strong>
              </div>
            ))}
          </div>
          <div className="week-allday">
            <span className="faint small">Journée</span>
            {Array.from({ length: 7 }, (_, i) => addDays(range.from, i)).map((d) => (
              <div key={iso(d)} onDoubleClick={() => newAt(d, 0, 'deadline')}>
                {events.filter((e) => e.all_day && iso(new Date(e.starts_at)) <= iso(d) && iso(d) <= iso(new Date(e.ends_at))).map((e) => <EventChip key={e.id} e={e} c={client(e.client_id)} onClick={() => edit(e)} />)}
                {markers.filter((m) => m.date === iso(d)).map((m, k) => <MarkerChip key={k} m={m} c={client(m.client_id)} />)}
              </div>
            ))}
          </div>
          <div className="week-body">
            <div className="hours">{HOURS.map((h) => <span key={h} style={{ height: HOUR_PX }}>{h} h</span>)}</div>
            {Array.from({ length: 7 }, (_, i) => addDays(range.from, i)).map((d) => (
              <div key={iso(d)} className="day-col" style={{ height: HOURS.length * HOUR_PX }}>
                {HOURS.map((h) => <div key={h} className="slot" style={{ height: HOUR_PX }} onClick={() => newAt(d, h)} />)}
                {sameDay(d, new Date()) && <NowLine />}
                {events.filter((e) => !e.all_day && sameDay(new Date(e.starts_at), d)).map((e) => {
                  const s = new Date(e.starts_at), en = new Date(e.ends_at)
                  const top = ((s.getHours() + s.getMinutes() / 60) - HOURS[0]) * HOUR_PX
                  const height = Math.max(20, ((+en - +s) / 3600000) * HOUR_PX - 2)
                  const c = client(e.client_id)
                  return (
                    <button key={e.id} className={`ev ${e.kind}`} style={{ top: Math.max(0, top), height, borderLeftColor: c?.color }} onClick={() => edit(e)}>
                      <strong>{e.title}</strong><small>{hm(s)} – {hm(en)}{c ? ` · ${c.name}` : ''}</small>
                    </button>
                  )
                })}
              </div>
            ))}
          </div>
        </div>
      )}

      {view === 'month' && (
        <div className="month">
          {['Lun.', 'Mar.', 'Mer.', 'Jeu.', 'Ven.', 'Sam.', 'Dim.'].map((d) => <div key={d} className="month-dow">{d}</div>)}
          {Array.from({ length: 42 }, (_, i) => addDays(range.from, i)).map((d) => {
            const dayEvents = events.filter((e) => iso(new Date(e.starts_at)) <= iso(d) && iso(d) <= iso(new Date(e.ends_at)))
            const dayMarks = markers.filter((m) => m.date === iso(d))
            const items = dayEvents.length + dayMarks.length
            return (
              <div key={iso(d)} className={`month-cell ${d.getMonth() !== cursor.getMonth() ? 'out' : ''} ${sameDay(d, new Date()) ? 'today' : ''}`} onClick={() => newAt(d)}>
                <span className="num">{d.getDate()}</span>
                {dayEvents.slice(0, 3).map((e) => <EventChip key={e.id} e={e} c={client(e.client_id)} onClick={(ev) => { ev.stopPropagation(); edit(e) }} />)}
                {dayMarks.slice(0, Math.max(0, 3 - dayEvents.length)).map((m, k) => <MarkerChip key={k} m={m} c={client(m.client_id)} />)}
                {items > 3 && <small className="faint">+{items - 3}</small>}
              </div>
            )
          })}
        </div>
      )}

      {view === 'timeline' && <Timeline projects={projects} />}

      {draft && <EventEditor studioId={studioId} draft={draft} clients={clients} onClose={() => setDraft(null)} onSaved={() => { setDraft(null); reload() }} />}
    </div>
  )
}

function NowLine() {
  const n = new Date()
  const top = ((n.getHours() + n.getMinutes() / 60) - HOURS[0]) * HOUR_PX
  if (top < 0 || top > HOURS.length * HOUR_PX) return null
  return <div className="now-line" style={{ top }} />
}

function EventChip({ e, c, onClick }: { e: CalEvent; c?: Client; onClick: (ev: React.MouseEvent) => void }) {
  return (
    <button className={`chip-ev ${e.kind}`} onClick={onClick} title={e.title}>
      <i style={{ background: c?.color ?? '#888' }} />{!e.all_day && <small>{hm(new Date(e.starts_at))}</small>}{e.title}
    </button>
  )
}

function MarkerChip({ m, c }: { m: Marker; c?: Client }) {
  return (
    <button className={`chip-ev marker ${m.kind}`} onClick={(ev) => { ev.stopPropagation(); navigate(m.target.split('?')[0]) }} title={m.title}>
      <i style={{ background: c?.color ?? '#555' }} />{m.title}
    </button>
  )
}

function EventEditor({ studioId, draft, clients, onClose, onSaved }: { studioId: string; draft: Draft; clients: Client[]; onClose: () => void; onSaved: () => void }) {
  const [d, setD] = useState(draft)
  const [err, setErr] = useState<string | null>(null)
  const save = () => {
    const start = d.all_day ? new Date(`${d.day}T00:00:00Z`) : new Date(`${d.day}T${d.time}:00`)
    const end = d.all_day ? start : new Date(+start + d.duration * 60000)
    const v: EventInput = {
      title: d.title ?? '', kind: d.kind ?? 'call', starts_at: start.toISOString(), ends_at: end.toISOString(), all_day: !!d.all_day,
      client_id: d.client_id ?? null, project_id: d.project_id ?? null, location: d.location ?? null, notes: d.notes ?? '',
    }
    setErr(null)
    ;(d.id ? api.updateEvent(studioId, d.id, v) : api.createEvent(studioId, v)).then(onSaved, (e) => setErr(e.message))
  }
  return (
    <div className="overlay" onClick={onClose}>
      <form className="modal" onClick={(e) => e.stopPropagation()} onSubmit={(e) => { e.preventDefault(); save() }}>
        <div className="modal-head"><h2><CalendarDays size={14} /> {d.id ? "Modifier l'événement" : 'Nouvel événement'}</h2><button type="button" className="icon-btn" onClick={onClose}><X size={14} /></button></div>
        <input className="input" autoFocus placeholder="Titre (ex. Présentation des directions)" value={d.title ?? ''} onChange={(e) => setD({ ...d, title: e.target.value })} />
        <div className="segmented">
          {(Object.keys(KIND) as CalEvent['kind'][]).map((k) => <button type="button" key={k} className={d.kind === k ? 'on' : ''} onClick={() => setD({ ...d, kind: k, all_day: k === 'call' ? false : d.all_day })}>{KIND[k]}</button>)}
        </div>
        <div className="row">
          <input className="input" type="date" value={d.day} onChange={(e) => setD({ ...d, day: e.target.value })} />
          {!d.all_day && <input className="input" type="time" value={d.time} onChange={(e) => setD({ ...d, time: e.target.value })} />}
          {!d.all_day && (
            <select className="select" value={d.duration} onChange={(e) => setD({ ...d, duration: +e.target.value })}>
              {[15, 30, 45, 60, 90, 120, 180].map((m) => <option key={m} value={m}>{m < 60 ? `${m} min` : `${m / 60} h`.replace('.5', ' h 30').replace(' h h', ' h')}</option>)}
            </select>
          )}
        </div>
        <label className="small" style={{ display: 'flex', gap: 8, alignItems: 'center' }}><input type="checkbox" checked={!!d.all_day} onChange={(e) => setD({ ...d, all_day: e.target.checked })} />Toute la journée</label>
        <select className="select" value={d.client_id ?? ''} onChange={(e) => setD({ ...d, client_id: e.target.value || null })}>
          <option value="">Sans client</option>
          {clients.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
        </select>
        <input className="input" placeholder="Lieu ou lien de visio" value={d.location ?? ''} onChange={(e) => setD({ ...d, location: e.target.value })} />
        <textarea className="textarea" rows={2} placeholder="Notes" value={d.notes ?? ''} onChange={(e) => setD({ ...d, notes: e.target.value })} />
        {d.client_id && <p className="faint small">Le client voit ce rendez-vous dans son espace.</p>}
        {err && <p className="error">{err}</p>}
        <div className="row-end">
          {d.id && <button type="button" className="btn sm ghost" onClick={() => api.deleteEvent(studioId, d.id!).then(onSaved)}><Trash2 size={12} />Supprimer</button>}
          <button className="btn sm primary" disabled={!d.title?.trim()}>Enregistrer</button>
        </div>
      </form>
    </div>
  )
}

/** Projets sur une frise de mois, avec leurs phases. */
function Timeline({ projects }: { projects: ProjectSummary[] }) {
  const dated = projects.filter((p) => p.start_date && p.end_date)
  if (!dated.length) return <p className="muted" style={{ padding: 24 }}>Ajoutez des dates de début et de fin aux projets pour les voir ici.</p>
  const min = new Date(Math.min(...dated.map((p) => +new Date(p.start_date!))))
  const max = new Date(Math.max(...dated.map((p) => +new Date(p.end_date!))))
  const start = new Date(min.getFullYear(), min.getMonth(), 1)
  const end = new Date(max.getFullYear(), max.getMonth() + 1, 1)
  const total = +end - +start
  const months: Date[] = []
  for (let m = new Date(start); m < end; m = new Date(m.getFullYear(), m.getMonth() + 1, 1)) months.push(m)
  const pct = (d: Date) => ((+d - +start) / total) * 100
  const now = pct(new Date())
  return (
    <div className="timeline card">
      <div className="tl-months">
        <span />
        <div>{months.map((m) => <span key={iso(m)} style={{ left: `${pct(m)}%` }}>{m.toLocaleDateString('fr-FR', { month: 'short', year: '2-digit' })}</span>)}</div>
      </div>
      {dated.map((p) => {
        const s = new Date(p.start_date!), e = new Date(p.end_date!)
        return (
          <div key={p.id} className="tl-row">
            <button className="tl-name" onClick={() => navigate(`/clients/${p.client_id}`)}><Pastille name={p.client_name} color={p.client_color} size={16} /><span>{p.client_name}<small>{p.name}</small></span></button>
            <div className="tl-track">
              {now >= 0 && now <= 100 && <i className="tl-now" style={{ left: `${now}%` }} />}
              <div className="tl-bar" style={{ left: `${pct(s)}%`, width: `${Math.max(1, pct(e) - pct(s))}%` }}>
                {p.phases.map((ph) => (
                  <span key={ph.name} title={`${ph.name} · ${ph.done}/${ph.total}`} style={{ flex: Math.max(1, ph.total) }}>
                    <b style={{ width: `${ph.total ? (ph.done / ph.total) * 100 : 0}%`, background: p.client_color }} />
                    <em>{ph.name}</em>
                  </span>
                ))}
              </div>
            </div>
          </div>
        )
      })}
    </div>
  )
}
