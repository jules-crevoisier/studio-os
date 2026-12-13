import { BellRing, ChevronLeft, ChevronRight, Plus, Repeat, Send, Trash2, Wallet, X } from 'lucide-react'
import { useCallback, useEffect, useMemo, useState } from 'react'
import {
  api, type Bucket, type Client, type Cycle, type FinanceOverview, type Invoice, type OpenInvoice, type Payments,
  type ReminderSettings, type Subscription, type SubscriptionInput, type Subscriptions,
} from '../api'
import { euros, frDate } from '../components/Docs'
import { EmptyState } from '../components/EmptyState'
import { Pastille } from '../components/PhaseBar'
import { navigate } from '../router'

type Tab = 'clients' | 'abonnements' | 'relances'
const today = () => new Date().toISOString().slice(0, 10)
const MONTHS = ['janv.', 'févr.', 'mars', 'avr.', 'mai', 'juin', 'juil.', 'août', 'sept.', 'oct.', 'nov.', 'déc.']
const BUCKETS: [Bucket, string][] = [['a_venir', 'À venir'], ['1_30', '1 à 30 j'], ['31_60', '31 à 60 j'], ['61_90', '61 à 90 j'], ['90_plus', '+ de 90 j']]
const STATE: Record<OpenInvoice['state'], [string, string]> = { overdue: ['En retard', 'red'], partial: ['Partiellement payée', 'amber'], sent: ['Envoyée', 'blue'] }
const CYCLES: Record<Cycle, string> = { monthly: 'Mensuel', quarterly: 'Trimestriel', yearly: 'Annuel' }
/** Palette catégorielle (thème sombre), attribuée dans l'ordre, jamais recyclée. */
const CAT = ['#338ced', '#e76624', '#00a888', '#d28e05', '#e24d8b', '#0aac23', '#9887ef', '#eb6263']
const short = (cents: number) => {
  const e = cents / 100
  return e >= 1000 ? `${(e / 1000).toLocaleString('fr-FR', { maximumFractionDigits: 1 })} k€` : `${Math.round(e)} €`
}
const parseEuros = (v: string) => Math.round((parseFloat(v.replace(/\s/g, '').replace(',', '.')) || 0) * 100)
const daysFrom = (d: string) => Math.round((+new Date(today()) - +new Date(d)) / 86400000)

export function FinancePage({ studioId, clients, tab }: { studioId: string; clients: Client[]; tab: Tab }) {
  return (
    <div className="finance">
      <div className="segmented" style={{ alignSelf: 'flex-start' }}>
        {([['clients', 'Clients'], ['abonnements', 'Abonnements'], ['relances', 'Relances']] as const).map(([k, l]) => (
          <button key={k} className={tab === k ? 'on' : ''} onClick={() => navigate(k === 'clients' ? '/finance' : `/finance/${k}`)}>{l}</button>
        ))}
      </div>
      {tab === 'clients' && <ClientsTab studioId={studioId} clients={clients} />}
      {tab === 'abonnements' && <SubscriptionsTab studioId={studioId} />}
      {tab === 'relances' && <RemindersTab studioId={studioId} />}
    </div>
  )
}

// ---------------------------------------------------------------- Clients

function ClientsTab({ studioId, clients }: { studioId: string; clients: Client[] }) {
  const [year, setYear] = useState(new Date().getFullYear())
  const [data, setData] = useState<FinanceOverview | null>(null)
  const [cashing, setCashing] = useState<string | null>(null)
  const [flash, setFlash] = useState<string | null>(null)
  const [err, setErr] = useState<string | null>(null)
  const reload = useCallback(() => api.finance(studioId, year).then(setData), [studioId, year])
  useEffect(() => { reload() }, [reload])
  const client = (id: string) => clients.find((c) => c.id === id)
  if (!data) return null

  const isCurrent = year === new Date().getFullYear()
  const base = isCurrent ? data.received_last_year_to_date : data.received_last_year
  const delta = base > 0 ? Math.round(((data.received - base) / base) * 100) : null
  const remind = (i: OpenInvoice) => {
    setErr(null)
    api.remind(studioId, i.id).then((r) => { setFlash(`Relance envoyée à ${r.sent_to}`); setTimeout(() => setFlash(null), 3000); reload() }, (e) => setErr(e.message))
  }

  return (
    <>
      <div className="fin-year">
        <button className="icon-btn" onClick={() => setYear(year - 1)} title="Année précédente"><ChevronLeft size={15} /></button>
        <strong>{year}</strong>
        <button className="icon-btn" disabled={isCurrent} onClick={() => setYear(year + 1)} title="Année suivante"><ChevronRight size={15} /></button>
      </div>
      <div className="kpis">
        <div className="kpi">
          <span>Encaissé en {year}</span>
          <strong>{euros(data.received)}</strong>
          <small className={delta == null ? 'faint' : delta >= 0 ? 'up' : 'down'}>
            {delta == null ? `Rien en ${year - 1} à comparer` : `${delta >= 0 ? '+' : ''}${delta} % vs ${year - 1}${isCurrent ? ' à date' : ''}`}
          </small>
        </div>
        <div className="kpi"><span>À encaisser</span><strong>{euros(data.open_total)}</strong><small className="faint">{data.open.length} facture{data.open.length > 1 ? 's' : ''} ouverte{data.open.length > 1 ? 's' : ''}</small></div>
        <div className="kpi"><span>En retard</span><strong className={data.overdue_total ? 'down' : ''}>{euros(data.overdue_total)}</strong><small className="faint">{data.open.filter((o) => o.state === 'overdue').length} facture(s) échue(s)</small></div>
        <button className="kpi link-kpi" onClick={() => navigate('/finance/relances')}>
          <span>Relances automatiques</span>
          <strong>{data.reminders_enabled ? 'Activées' : 'Désactivées'}</strong>
          <small className="faint">J-3, jour J, J+3 puis chaque semaine</small>
        </button>
      </div>

      <div className="card fin-chart">
        <div className="fin-card-head">
          <strong>Encaissements par mois</strong>
          <div className="legend"><span><i style={{ background: '#338ced' }} />{year}</span><span><i style={{ background: '#5a5a5a' }} />{year - 1}</span></div>
        </div>
        <MonthBars months={data.months} year={year} />
      </div>

      <div className="card">
        <div className="fin-card-head">
          <strong>Factures ouvertes</strong>
          {flash && <span className="badge green">{flash}</span>}
          {err && <span className="error small">{err}</span>}
        </div>
        <div className="aging">
          {BUCKETS.map(([k, l]) => (
            <div key={k} className={`aging-cell ${k !== 'a_venir' && data.aging[k] > 0 ? 'late' : ''}`}>
              <span>{l}</span><strong>{euros(data.aging[k])}</strong>
            </div>
          ))}
        </div>
        {data.open.length === 0 ? (
          <p className="muted small" style={{ padding: '12px 16px' }}>Tout est encaissé. Rien à relancer.</p>
        ) : (
          <table className="fin-table">
            <thead><tr><th>Client</th><th>Facture</th><th>Échéance</th><th className="num-col">Reste dû</th><th>Statut</th><th /></tr></thead>
            <tbody>
              {data.open.map((o) => {
                const c = client(o.client_id)
                const late = daysFrom(o.due_date)
                return (
                  <tr key={o.id}>
                    <td>{c && <span className="cell-client"><Pastille name={c.name} color={c.color} size={16} />{c.name}</span>}</td>
                    <td><button className="link" onClick={() => navigate(`/clients/${o.client_id}/factures/${o.id}`)}>{o.number}</button></td>
                    <td>
                      {frDate(o.due_date)}
                      <span className={`faint small ${late > 0 ? 'late-text' : ''}`}> · {late > 0 ? `${late} j de retard` : late === 0 ? "aujourd'hui" : `dans ${-late} j`}</span>
                    </td>
                    <td className="num-col">
                      {euros(o.remaining)}
                      {o.paid > 0 && <div className="faint small">sur {euros(o.total)}</div>}
                    </td>
                    <td>
                      <span className={`badge ${STATE[o.state][1]}`}>{STATE[o.state][0]}</span>
                      {o.last_reminder && <div className="faint small" title={`${o.reminders} relance(s)`}>Relancée le {frDate(o.last_reminder)}</div>}
                    </td>
                    <td className="row-actions">
                      <button className="btn sm" onClick={() => remind(o)} title="Envoyer une relance par e-mail"><Send size={12} />Relancer</button>
                      <button className="btn sm" onClick={() => setCashing(cashing === o.id ? null : o.id)}><Wallet size={12} />Encaisser</button>
                      {cashing === o.id && <CashPopover studioId={studioId} invoiceId={o.id} remaining={o.remaining} onDone={() => { setCashing(null); reload() }} onClose={() => setCashing(null)} />}
                    </td>
                  </tr>
                )
              })}
            </tbody>
          </table>
        )}
      </div>

      <div className="card">
        <div className="fin-card-head"><strong>Par client</strong><span className="faint small">Encaissé en {year} et reste dû aujourd'hui</span></div>
        <table className="fin-table">
          <thead><tr><th>Client</th><th className="num-col">Encaissé</th><th className="num-col">Ouvert</th><th className="num-col">Dont en retard</th><th style={{ width: '30%' }} /></tr></thead>
          <tbody>
            {data.clients.map((r) => {
              const c = client(r.client_id)
              const max = Math.max(...data.clients.map((x) => x.paid + x.open), 1)
              return (
                <tr key={r.client_id}>
                  <td>{c && <span className="cell-client"><Pastille name={c.name} color={c.color} size={16} />{c.name}</span>}</td>
                  <td className="num-col">{euros(r.paid)}</td>
                  <td className="num-col">{euros(r.open)}</td>
                  <td className={`num-col ${r.overdue ? 'late-text' : 'faint'}`}>{euros(r.overdue)}</td>
                  <td>
                    <div className="split-bar" title={`Encaissé ${euros(r.paid)} · Ouvert ${euros(r.open)}`}>
                      <i style={{ width: `${(r.paid / max) * 100}%`, background: '#338ced' }} />
                      {r.open > 0 && <i style={{ width: `${(r.open / max) * 100}%`, background: '#5a5a5a' }} />}
                    </div>
                  </td>
                </tr>
              )
            })}
          </tbody>
        </table>
      </div>
    </>
  )
}

/** Histogramme mensuel : année en cours (bleu) et année précédente (gris), info-bulle au survol. */
function MonthBars({ months, year }: { months: FinanceOverview['months']; year: number }) {
  const [hover, setHover] = useState<number | null>(null)
  const max = Math.max(...months.flatMap((m) => [m.received, m.last_year]), 1)
  const step = niceStep(max / 4)
  const top = Math.ceil(max / step) * step
  const ticks = Array.from({ length: Math.round(top / step) + 1 }, (_, i) => i * step)
  return (
    <div className="bars">
      <div className="bars-axis">{ticks.slice().reverse().map((t) => <span key={t}>{short(t)}</span>)}</div>
      <div className="bars-plot">
        {ticks.map((t) => <div key={t} className="bars-grid" style={{ bottom: `${(t / top) * 100}%` }} />)}
        {months.map((m, i) => (
          <div key={m.month} className={`bars-group ${hover === i ? 'hover' : ''}`} onMouseEnter={() => setHover(i)} onMouseLeave={() => setHover(null)}>
            <div className="bars-pair">
              <i style={{ height: `${(m.received / top) * 100}%`, background: '#338ced' }} />
              <i style={{ height: `${(m.last_year / top) * 100}%`, background: '#5a5a5a' }} />
            </div>
            <span className="bars-label">{MONTHS[i]}</span>
            {hover === i && (
              <div className="bars-tip">
                <strong>{MONTHS[i]}</strong>
                <span><i style={{ background: '#338ced' }} />{year} <b>{euros(m.received)}</b></span>
                <span><i style={{ background: '#5a5a5a' }} />{year - 1} <b>{euros(m.last_year)}</b></span>
              </div>
            )}
          </div>
        ))}
      </div>
    </div>
  )
}

function niceStep(raw: number) {
  const p = Math.pow(10, Math.floor(Math.log10(Math.max(raw, 1))))
  const n = raw / p
  return (n <= 1 ? 1 : n <= 2 ? 2 : n <= 5 ? 5 : 10) * p
}

function CashPopover({ studioId, invoiceId, remaining, onDone, onClose }: { studioId: string; invoiceId: string; remaining: number; onDone: () => void; onClose: () => void }) {
  const [amount, setAmount] = useState((remaining / 100).toString().replace('.', ','))
  const [date, setDate] = useState(today())
  const [err, setErr] = useState<string | null>(null)
  const submit = (e: React.FormEvent) => {
    e.preventDefault()
    api.addPayment(studioId, invoiceId, { amount: parseEuros(amount), paid_on: date }).then(onDone, (e) => setErr(e.message))
  }
  return (
    <form className="card pop cash-pop" onSubmit={submit}>
      <div className="row" style={{ alignItems: 'center' }}><strong style={{ flex: 1 }}>Enregistrer un paiement</strong><button type="button" className="icon-btn" onClick={onClose}><X size={14} /></button></div>
      <label className="field"><span>Montant reçu (€)</span><input className="input" autoFocus value={amount} onChange={(e) => setAmount(e.target.value)} /></label>
      <label className="field"><span>Reçu le</span><input className="input" type="date" max={today()} value={date} onChange={(e) => setDate(e.target.value)} /></label>
      <p className="faint small">Reste dû : {euros(remaining)}. Un montant inférieur laisse la facture partiellement payée.</p>
      {err && <p className="error small">{err}</p>}
      <button className="btn primary">Enregistrer</button>
    </form>
  )
}

/** Encaissements d'une facture publiée, affichés dans l'éditeur de facture. */
export function PaymentsPanel({ studioId, invoice, onChange }: { studioId: string; invoice: Invoice; onChange: () => void }) {
  const [p, setP] = useState<Payments | null>(null)
  const [adding, setAdding] = useState(false)
  const [flash, setFlash] = useState<string | null>(null)
  const [err, setErr] = useState<string | null>(null)
  const reload = useCallback(() => api.payments(studioId, invoice.id).then(setP), [studioId, invoice.id])
  useEffect(() => { reload() }, [reload])
  if (!p) return null
  const remaining = p.total - p.paid
  const done = (n: Payments) => { setP(n); setAdding(false); onChange() }
  return (
    <div className="card sec-edit payments">
      <div className="row" style={{ alignItems: 'center' }}>
        <strong style={{ flex: 1 }}>Paiements</strong>
        <span className="muted small" style={{ whiteSpace: "nowrap" }}>{euros(p.paid)} reçus sur {euros(p.total)}</span>
      </div>
      <div className="split-bar"><i style={{ width: `${p.total ? (p.paid / p.total) * 100 : 0}%`, background: 'var(--green)' }} /></div>
      {p.payments.map((x) => (
        <div key={x.id} className="pay-row">
          <span>{frDate(x.paid_on)}</span>
          <span className="faint" style={{ flex: 1 }}>{x.note}</span>
          <span>{euros(x.amount)}</span>
          <button className="icon-btn" title="Annuler ce paiement" onClick={() => api.deletePayment(studioId, invoice.id, x.id).then(done, (e) => setErr(e.message))}><Trash2 size={13} /></button>
        </div>
      ))}
      {p.status === 'sent' && (
        <div className="row pay-actions" style={{ position: "relative" }}>
          <button className="btn sm" onClick={() => setAdding(!adding)}><Wallet size={12} />Enregistrer un paiement</button>
          <button className="btn sm" onClick={() => { setErr(null); api.remind(studioId, invoice.id).then((r) => { setFlash(`Relance envoyée à ${r.sent_to}`); setTimeout(() => setFlash(null), 3000) }, (e) => setErr(e.message)) }}><Send size={12} />Relancer</button>
          {adding && <CashPopover studioId={studioId} invoiceId={invoice.id} remaining={remaining} onDone={() => { setAdding(false); reload(); onChange() }} onClose={() => setAdding(false)} />}
        </div>
      )}
      {flash && <p className="small" style={{ color: 'var(--green)' }}>{flash}</p>}
      {err && <p className="error small">{err}</p>}
    </div>
  )
}

// ---------------------------------------------------------------- Abonnements

const blankSub = (): SubscriptionInput => ({ name: '', amount: 0, currency: 'EUR', cycle: 'monthly', anchor_date: today(), category: 'Logiciels', url: '', active: true })

function SubscriptionsTab({ studioId }: { studioId: string }) {
  const [data, setData] = useState<Subscriptions | null>(null)
  const [month, setMonth] = useState(today().slice(0, 7))
  const [edit, setEdit] = useState<{ id: string | null; v: SubscriptionInput } | null>(null)
  const reload = useCallback(() => api.subscriptions(studioId, month).then(setData), [studioId, month])
  useEffect(() => { reload() }, [reload])
  const cats = useMemo(() => Object.keys(data?.by_category ?? {}).sort(), [data])
  if (!data) return null
  const color = (cat: string) => CAT[cats.indexOf(cat) % CAT.length] ?? '#5a5a5a'
  const byId = (id: string) => data.subscriptions.find((s) => s.id === id)
  const shiftMonth = (n: number) => {
    const [y, m] = month.split('-').map(Number)
    const d = new Date(y, m - 1 + n, 1)
    setMonth(`${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}`)
  }
  const monthLabel = new Date(month + '-01T00:00:00').toLocaleDateString('fr-FR', { month: 'long', year: 'numeric' })
  const monthTotal = data.renewals.reduce((a, r) => a + (byId(r.id)?.amount ?? 0), 0)
  const open = (s?: Subscription) => setEdit(s ? { id: s.id, v: { name: s.name, amount: s.amount, currency: s.currency, cycle: s.cycle, anchor_date: s.anchor_date, category: s.category, url: s.url ?? '', active: s.active } } : { id: null, v: blankSub() })

  if (!data.subscriptions.length && !edit)
    return <EmptyState icon={<Repeat size={14} />} kicker="Abonnements" title="Gardez un œil sur vos dépenses récurrentes" text="Logiciels, polices, hébergement, assurance : notez-les une fois, voyez ce qui part chaque mois et ce qui se renouvelle bientôt." action={<button className="btn primary" onClick={() => open()}><Plus size={14} />Ajouter un abonnement</button>} />

  return (
    <>
      <div className="kpis">
        <div className="kpi"><span>Par mois</span><strong>{euros(data.monthly_total)}</strong><small className="faint">Lissé sur l'année</small></div>
        <div className="kpi"><span>Par an</span><strong>{euros(data.yearly_total)}</strong><small className="faint">{data.subscriptions.filter((s) => s.active).length} abonnements actifs</small></div>
        <div className="kpi"><span>Prélevé en {monthLabel}</span><strong>{euros(monthTotal)}</strong><small className="faint">{data.renewals.length} prélèvement(s)</small></div>
      </div>

      <div className="subs-top">
        <div className="card subs-ring">
          <div className="fin-card-head"><strong>Par catégorie</strong><span className="faint small">coût mensuel</span></div>
          <div className="ring-wrap">
            <Ring values={cats.map((c) => ({ label: c, value: data.by_category[c], color: color(c) }))} total={data.monthly_total} />
            <ul className="ring-legend">
              {cats.map((c) => (
                <li key={c}><i style={{ background: color(c) }} /><span>{c}</span><b>{euros(data.by_category[c])}</b><small className="faint">{Math.round((data.by_category[c] / Math.max(data.monthly_total, 1)) * 100)} %</small></li>
              ))}
            </ul>
          </div>
        </div>
        <div className="card subs-month">
          <div className="fin-card-head">
            <button className="icon-btn" onClick={() => shiftMonth(-1)}><ChevronLeft size={14} /></button>
            <strong className="cap">{monthLabel}</strong>
            <button className="icon-btn" onClick={() => shiftMonth(1)}><ChevronRight size={14} /></button>
          </div>
          {data.renewals.length === 0 && <p className="muted small" style={{ padding: '4px 16px 16px' }}>Aucun prélèvement ce mois-ci.</p>}
          {data.renewals.map((r, i) => {
            const s = byId(r.id)
            if (!s) return null
            const past = r.date < today()
            return (
              <div key={i} className={`renew-row ${past ? 'past' : ''}`}>
                <span className="renew-date">{new Date(r.date + 'T00:00:00').getDate()}</span>
                <SubIcon s={s} color={color(s.category)} />
                <span style={{ flex: 1 }}>{s.name}<span className="faint small"> · {CYCLES[s.cycle].toLowerCase()}</span></span>
                <span>{euros(s.amount)}</span>
              </div>
            )
          })}
        </div>
      </div>

      <div className="card">
        <div className="fin-card-head">
          <strong>Tous les abonnements</strong>
          <span style={{ flex: 1 }} />
          <button className="btn primary sm" onClick={() => open()}><Plus size={13} />Ajouter</button>
        </div>
        <table className="fin-table hover-rows">
          <thead><tr><th>Nom</th><th>Catégorie</th><th>Cycle</th><th>Prochain prélèvement</th><th className="num-col">Montant</th><th className="num-col">Par mois</th></tr></thead>
          <tbody>
            {data.subscriptions.map((s) => (
              <tr key={s.id} className={s.active ? '' : 'inactive'} onClick={() => open(s)}>
                <td><span className="cell-client"><SubIcon s={s} color={color(s.category)} />{s.name}{!s.active && <span className="badge">En pause</span>}</span></td>
                <td><span className="cat-dot"><i style={{ background: color(s.category) }} />{s.category}</span></td>
                <td className="muted">{CYCLES[s.cycle]}</td>
                <td>{s.active ? frDate(s.next_payment) : '—'}</td>
                <td className="num-col">{euros(s.amount)}</td>
                <td className="num-col muted">{euros(s.monthly)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {edit && <SubEditor studioId={studioId} edit={edit} categories={cats} onClose={() => setEdit(null)} onSaved={() => { setEdit(null); reload() }} />}
    </>
  )
}

function SubIcon({ s, color }: { s: Subscription; color: string }) {
  return <span className="sub-icon" style={{ background: color + '26', color }}>{s.name.trim()[0]?.toUpperCase()}</span>
}

/** Anneau par catégorie : segments séparés de 2 px, info-bulle native par segment. */
function Ring({ values, total }: { values: { label: string; value: number; color: string }[]; total: number }) {
  const r = 52, c = 2 * Math.PI * r, gap = values.length > 1 ? 2 : 0
  let acc = 0
  return (
    <svg viewBox="0 0 140 140" className="ring">
      <circle cx="70" cy="70" r={r} fill="none" stroke="#ffffff0d" strokeWidth="14" />
      {values.map((v) => {
        const len = total ? (v.value / total) * c : 0
        const el = (
          <circle key={v.label} cx="70" cy="70" r={r} fill="none" stroke={v.color} strokeWidth="14"
            strokeDasharray={`${Math.max(len - gap, 0)} ${c}`} strokeDashoffset={-acc} transform="rotate(-90 70 70)">
            <title>{`${v.label} : ${euros(v.value)} par mois`}</title>
          </circle>
        )
        acc += len
        return el
      })}
      <text x="70" y="66" textAnchor="middle" className="ring-total">{short(total)}</text>
      <text x="70" y="84" textAnchor="middle" className="ring-sub">par mois</text>
    </svg>
  )
}

function SubEditor({ studioId, edit, categories, onClose, onSaved }: { studioId: string; edit: { id: string | null; v: SubscriptionInput }; categories: string[]; onClose: () => void; onSaved: () => void }) {
  const [v, setV] = useState(edit.v)
  const [amount, setAmount] = useState(edit.v.amount ? (edit.v.amount / 100).toString().replace('.', ',') : '')
  const [err, setErr] = useState<string | null>(null)
  const submit = (e: React.FormEvent) => {
    e.preventDefault()
    const body = { ...v, amount: parseEuros(amount), url: v.url?.trim() || null }
    ;(edit.id ? api.updateSubscription(studioId, edit.id, body) : api.createSubscription(studioId, body)).then(onSaved, (e) => setErr(e.message))
  }
  const remove = () => edit.id && confirm('Supprimer cet abonnement ?') && api.deleteSubscription(studioId, edit.id).then(onSaved)
  return (
    <div className="overlay" onClick={onClose}>
      <form className="modal" style={{ width: "min(460px, 92vw)" }} onClick={(e) => e.stopPropagation()} onSubmit={submit}>
        <div className="row" style={{ alignItems: 'center' }}><strong style={{ flex: 1 }}>{edit.id ? 'Modifier l’abonnement' : 'Nouvel abonnement'}</strong><button type="button" className="icon-btn" onClick={onClose}><X size={14} /></button></div>
        <label className="field"><span>Nom</span><input className="input" autoFocus placeholder="Figma" value={v.name} onChange={(e) => setV({ ...v, name: e.target.value })} /></label>
        <div className="row">
          <label className="field"><span>Montant (€)</span><input className="input" placeholder="15" value={amount} onChange={(e) => setAmount(e.target.value)} /></label>
          <label className="field"><span>Cycle</span>
            <select className="select" value={v.cycle} onChange={(e) => setV({ ...v, cycle: e.target.value as Cycle })}>
              {(Object.keys(CYCLES) as Cycle[]).map((k) => <option key={k} value={k}>{CYCLES[k]}</option>)}
            </select>
          </label>
        </div>
        <div className="row">
          <label className="field"><span>Un jour de prélèvement</span><input className="input" type="date" value={v.anchor_date} onChange={(e) => setV({ ...v, anchor_date: e.target.value })} /></label>
          <label className="field"><span>Catégorie</span>
            <input className="input" list="sub-cats" value={v.category} onChange={(e) => setV({ ...v, category: e.target.value })} />
            <datalist id="sub-cats">{[...new Set([...categories, 'Logiciels', 'Design', 'Organisation', 'Infrastructure', 'Administratif'])].map((c) => <option key={c} value={c} />)}</datalist>
          </label>
        </div>
        <label className="field"><span>Site (facultatif)</span><input className="input" placeholder="https://…" value={v.url ?? ''} onChange={(e) => setV({ ...v, url: e.target.value })} /></label>
        <label className="toggle-row"><input type="checkbox" checked={v.active} onChange={(e) => setV({ ...v, active: e.target.checked })} /><span>Actif</span><small className="faint">Décochez pour le mettre en pause sans le supprimer.</small></label>
        {err && <p className="error small">{err}</p>}
        <div className="row">
          {edit.id && <button type="button" className="btn ghost" onClick={remove}><Trash2 size={13} />Supprimer</button>}
          <span style={{ flex: 1 }} />
          <button className="btn primary">{edit.id ? 'Enregistrer' : 'Ajouter'}</button>
        </div>
      </form>
    </div>
  )
}

// ---------------------------------------------------------------- Relances

const SAMPLE: [string, string][] = [['client', 'Camille'], ['numero', '2026-0042'], ['montant', '1 800,00 €'], ['echeance', '20/12/2026'], ['lien', 'https://…/i/…'], ['studio', 'Votre studio']]
const render = (t: string) => SAMPLE.reduce((a, [k, v]) => a.replaceAll(`{${k}}`, v), t)

function RemindersTab({ studioId }: { studioId: string }) {
  const [v, setV] = useState<ReminderSettings | null>(null)
  const [tone, setTone] = useState<'before' | 'due' | 'after'>('after')
  const [state, setState] = useState<'idle' | 'saved' | string>('idle')
  useEffect(() => { api.reminderSettings(studioId).then(setV) }, [studioId])
  if (!v) return null
  const save = (next: ReminderSettings) => {
    setV(next)
    api.saveReminderSettings(studioId, next).then(() => { setState('saved'); setTimeout(() => setState('idle'), 2000) }, (e) => setState(e.message))
  }
  return (
    <>
      <div className="card setting-block">
        <div style={{ flex: 1 }}>
          <strong><BellRing size={14} style={{ verticalAlign: -2, marginRight: 6 }} />Relances automatiques</strong>
          <p className="muted small">Chaque facture envoyée et pas encore réglée reçoit un rappel par e-mail. Une relance manuelle récente compte comme faite, le client ne reçoit jamais deux e-mails d'affilée.</p>
        </div>
        <button className={`switch ${v.enabled ? 'on' : ''}`} role="switch" aria-checked={v.enabled} onClick={() => save({ ...v, enabled: !v.enabled })}><i /></button>
      </div>
      <div className="remind-steps">
        {[['J-3', 'Rappel amical', 'before'], ['Jour J', 'Échéance', 'due'], ['J+3', 'Premier retard', 'after'], ['J+10, J+17…', 'Chaque semaine', 'after']].map(([d, l, k], i) => (
          <div key={i} className={`remind-step ${v.enabled ? '' : 'off'}`}><strong>{d}</strong><span className="muted small">{l}</span><span className="faint small">texte « {k === 'before' ? 'avant' : k === 'due' ? 'jour J' : 'retard'} »</span></div>
        ))}
      </div>
      <div className="card remind-edit">
        <div className="fin-card-head">
          <div className="segmented">
            {([['before', 'Avant échéance'], ['due', 'Jour J'], ['after', 'En retard']] as const).map(([k, l]) => <button key={k} className={tone === k ? 'on' : ''} onClick={() => setTone(k)}>{l}</button>)}
          </div>
          <span style={{ flex: 1 }} />
          <span className={state === 'saved' ? 'small' : 'error small'} style={state === 'saved' ? { color: 'var(--green)' } : undefined}>{state === 'saved' ? 'Enregistré' : state === 'idle' ? '' : state}</span>
        </div>
        <div className="remind-cols">
          <div>
            <textarea className="textarea" rows={11} value={v.texts[tone]} onChange={(e) => setV({ ...v, texts: { ...v.texts, [tone]: e.target.value } })} onBlur={() => save(v)} />
            <div className="var-chips">
              {SAMPLE.map(([k]) => <button key={k} className="chip" onClick={() => setV({ ...v, texts: { ...v.texts, [tone]: v.texts[tone] + `{${k}}` } })}>{`{${k}}`}</button>)}
            </div>
          </div>
          <div className="mail-preview">
            <span className="faint small">Aperçu</span>
            <pre>{render(v.texts[tone])}</pre>
          </div>
        </div>
      </div>
    </>
  )
}
