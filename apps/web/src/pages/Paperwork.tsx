import { ArrowLeft, Download, FileSignature, Plus, Receipt, Trash2 } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { api, type StripeConfig, type Client, type Contract, type Invoice, type ProjectSummary, type StudioSettings, type Studio } from '../api'
import { ContractPage, InvoicePage, euros, frDate } from '../components/Docs'
import { PaymentsPanel } from './Finance'
import { EmptyState } from '../components/EmptyState'
import { navigate } from '../router'

const CONTRACT_STATUS: Record<Contract['status'], [string, string]> = {
  draft: ['Brouillon', ''], sent: ['En attente du client', 'blue'], signed: ['Signé', 'green'], void: ['Annulé', 'red'],
}
const INVOICE_STATUS: Record<Invoice['status'], [string, string]> = {
  draft: ['Brouillon', ''], sent: ['Envoyée', 'blue'], paid: ['Payée', 'green'], void: ['Annulée', 'red'],
}

/** Enregistrement automatique, une demi-seconde après la dernière frappe. */
export function useAutosave<T>(value: T | null, save: (v: T) => Promise<unknown>, enabled: boolean) {
  const last = useRef<string | null>(null)
  const [state, setState] = useState<'idle' | 'saving' | 'saved' | 'error'>('idle')
  const [error, setError] = useState<string | null>(null)
  useEffect(() => {
    if (!value || !enabled) return
    const json = JSON.stringify(value)
    if (last.current === null) { last.current = json; return }
    if (json === last.current) return
    setState('saving')
    const t = setTimeout(() => save(value).then(() => { last.current = json; setState('saved'); setError(null) }, (e) => { setState('error'); setError(e.message) }), 500)
    return () => clearTimeout(t)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [value, enabled])
  return { state, error }
}

const copyLink = (path: string) => navigator.clipboard.writeText(`${location.origin}${path}`)

// ---------- Contrats ----------

export function Contracts({ studio, client, project }: { studio: Studio; client: Client; project?: ProjectSummary }) {
  const [list, setList] = useState<Contract[] | null>(null)
  const [err, setErr] = useState<string | null>(null)
  useEffect(() => { api.contracts(studio.id, client.id).then(setList) }, [studio.id, client.id])
  const create = () => api.createContract(studio.id, client.id, project?.id).then((c) => navigate(`/clients/${client.id}/contrats/${c.id}`), (e) => setErr(e.message))
  if (!list) return null
  if (!list.length)
    return <EmptyState icon={<FileSignature size={14} />} kicker="Contrats" title="Un contrat clair avant de commencer" text="Partez de notre modèle en 12 clauses, ajustez-le, signez en l'envoyant : le client signe en ligne." action={<button className="btn primary" onClick={create}><Plus size={14} />Nouveau contrat</button>} />
  return (
    <>
      <div className="row" style={{ justifyContent: 'flex-end', marginBottom: 12, flex: 'none' }}>
        <button className="btn primary sm" style={{ flex: 'none' }} onClick={create}><Plus size={13} />Nouveau contrat</button>
      </div>
      {err && <p className="error">{err}</p>}
      <div className="card list-rows">
        {list.map((c) => (
          <button key={c.id} className="list-row" onClick={() => navigate(`/clients/${client.id}/contrats/${c.id}`)}>
            <FileSignature size={15} className="muted" />
            <span style={{ flex: 1 }}>{c.title}{c.version > 1 && <span className="faint"> · v{c.version}</span>}</span>
            <span className="muted small">{frDate(c.updated_at)}</span>
            <span className={`badge ${CONTRACT_STATUS[c.status][1]}`}>{CONTRACT_STATUS[c.status][0]}</span>
          </button>
        ))}
      </div>
    </>
  )
}

export function ContractEditor({ studio, client, id }: { studio: Studio; client: Client; id: string }) {
  const [c, setC] = useState<Contract | null>(null)
  const [draft, setDraft] = useState<Pick<Contract, 'title' | 'effective_date' | 'sections'> | null>(null)
  const [signer, setSigner] = useState('')
  const [err, setErr] = useState<string | null>(null)
  const [settings, setSettings] = useState<StudioSettings | null>(null)
  useEffect(() => {
    api.contract(studio.id, id).then((c) => { setC(c); setDraft({ title: c.title, effective_date: c.effective_date, sections: c.sections }) })
    api.settings(studio.id).then(setSettings)
  }, [studio.id, id])
  const editable = c?.status === 'draft'
  const save = useAutosave(draft, (v) => api.saveContract(studio.id, id, v).then(setC), editable)
  if (!c || !draft) return null

  const setSec = (i: number, k: 'title' | 'body', v: string) =>
    setDraft({ ...draft, sections: draft.sections.map((s, j) => (j === i ? { ...s, [k]: v } : s)) })
  const act = (p: Promise<Contract>) => { setErr(null); p.then((n) => { if (n.id !== c.id) navigate(`/clients/${client.id}/contrats/${n.id}`); else setC(n) }, (e) => setErr(e.message)) }

  return (
    <>
      <div className="row no-print" style={{ alignItems: 'center', marginBottom: 16, flex: 'none' }}>
        <button className="btn ghost sm" style={{ flex: 'none' }} onClick={() => navigate(`/clients/${client.id}/contrats`)}><ArrowLeft size={13} />Contrats</button>
        <span className={`badge ${CONTRACT_STATUS[c.status][1]}`} style={{ flex: 'none' }}>{CONTRACT_STATUS[c.status][0]}</span>
        <span className="faint small">{editable ? (save.state === 'saving' ? 'Enregistrement…' : save.state === 'saved' ? 'Enregistré' : '') : ''}</span>
        <div style={{ flex: 1 }} />
        {c.status !== 'draft' && <button className="btn sm" style={{ flex: 'none' }} onClick={() => copyLink(`/c/${c.token}`)}>Copier le lien de signature</button>}
        {c.status === 'sent' && <button className="btn sm" style={{ flex: 'none' }} onClick={() => act(api.reissueContract(studio.id, c.id))}>Annuler et réémettre</button>}
      </div>
      {(err || save.error) && <p className="error" style={{ marginBottom: 12 }}>{err ?? save.error}</p>}
      <div className="editor">
        <div className="editor-form">
          {editable ? (
            <>
              <label className="field"><span>Titre</span><input className="input" value={draft.title} onChange={(e) => setDraft({ ...draft, title: e.target.value })} /></label>
              <label className="field"><span>Date d'effet</span><input className="input" type="date" value={draft.effective_date ?? ''} onChange={(e) => setDraft({ ...draft, effective_date: e.target.value || null })} /></label>
              {draft.sections.map((s, i) => (
                <div key={i} className="card sec-edit">
                  <div className="row">
                    <input className="input" value={s.title} onChange={(e) => setSec(i, 'title', e.target.value)} />
                    <button className="icon-btn" style={{ flex: 'none' }} title="Supprimer" onClick={() => setDraft({ ...draft, sections: draft.sections.filter((_, j) => j !== i) })}><Trash2 size={14} /></button>
                  </div>
                  <textarea className="textarea" rows={4} value={s.body} onChange={(e) => setSec(i, 'body', e.target.value)} />
                </div>
              ))}
              <button className="btn" onClick={() => setDraft({ ...draft, sections: [...draft.sections, { title: 'Nouvelle clause', body: '' }] })}><Plus size={13} />Ajouter une clause</button>
              <div className="card sec-edit">
                <strong>Signer et envoyer</strong>
                <p className="muted small">Votre signature est apposée à l'envoi. Le contrat ne sera plus modifiable, sauf en le réémettant.</p>
                <input className="input" placeholder="Votre nom complet" value={signer} onChange={(e) => setSigner(e.target.value)} />
                <button className="btn primary" disabled={signer.trim().length < 2} onClick={() => act(api.publishContract(studio.id, c.id, signer))}>Signer et envoyer</button>
              </div>
            </>
          ) : (
            <div className="card sec-edit">
              <p className="muted small">
                {c.status === 'signed' ? `Signé par ${c.client_signer} le ${new Date(c.client_signed_at!).toLocaleString('fr-FR')}.` : c.status === 'sent' ? 'Envoyé : le client peut le lire et le signer depuis son lien.' : 'Ce contrat a été annulé et remplacé.'}
              </p>
              <a className="btn" style={{ textDecoration: 'none' }} href={`/api/studios/${studio.id}/contracts/${c.id}/pdf`} download><Download size={13} />Télécharger le PDF</a>
            </div>
          )}
        </div>
        <div className="editor-preview"><ContractPage c={{ ...c, ...draft }} studioName={settings?.legal_name || studio.name} clientName={client.name} /></div>
      </div>
    </>
  )
}

// ---------- Factures ----------

export function Invoices({ studio, client, project }: { studio: Studio; client: Client; project?: ProjectSummary }) {
  const [list, setList] = useState<Invoice[] | null>(null)
  const [err, setErr] = useState<string | null>(null)
  useEffect(() => { api.invoices(studio.id, client.id).then(setList) }, [studio.id, client.id])
  const create = () => api.createInvoice(studio.id, client.id, project?.id).then((i) => navigate(`/clients/${client.id}/factures/${i.id}`), (e) => setErr(e.message))
  if (!list) return null
  if (!list.length)
    return <EmptyState icon={<Receipt size={14} />} kicker="Factures" title="Facturez sans quitter le projet" text="Numérotation continue, mentions légales et TVA calculées pour vous. Le client reçoit un lien vers sa facture." action={<button className="btn primary" onClick={create}><Plus size={14} />Nouvelle facture</button>} />
  const open = list.filter((i) => i.status === 'sent').reduce((a, i) => a + i.totals.total - i.paid, 0)
  const paid = list.filter((i) => i.status !== 'draft').reduce((a, i) => a + i.paid, 0)
  return (
    <>
      <div className="row" style={{ alignItems: 'center', marginBottom: 12 }}>
        <span className="muted small">Payé <strong style={{ color: 'var(--text)' }}>{euros(paid)}</strong> · En attente <strong style={{ color: 'var(--text)' }}>{euros(open)}</strong></span>
        <div style={{ flex: 1 }} />
        <button className="btn primary sm" style={{ flex: 'none' }} onClick={create}><Plus size={13} />Nouvelle facture</button>
      </div>
      {err && <p className="error">{err}</p>}
      <div className="card list-rows">
        {list.map((i) => {
          const [label, cls] = i.overdue ? ['En retard', 'red'] : i.status === 'sent' && i.paid > 0 ? ['Partiellement payée', 'amber'] : INVOICE_STATUS[i.status]
          return (
            <button key={i.id} className="list-row" onClick={() => navigate(`/clients/${client.id}/factures/${i.id}`)}>
              <Receipt size={15} className="muted" />
              <span style={{ flex: 1 }}>{i.number ?? 'Brouillon'} <span className="faint">· {i.lines[0]?.description || 'Sans description'}</span></span>
              <span className="muted small">échéance {frDate(i.due_date)}</span>
              <span style={{ width: 96, textAlign: 'right' }}>{euros(i.totals.total)}</span>
              <span className={`badge ${cls}`}>{label}</span>
            </button>
          )
        })}
      </div>
    </>
  )
}

export function InvoiceEditor({ studio, client, id }: { studio: Studio; client: Client; id: string }) {
  const [inv, setInv] = useState<Invoice | null>(null)
  const [draft, setDraft] = useState<Pick<Invoice, 'issue_date' | 'due_date' | 'lines' | 'vat_rate' | 'notes' | 'payment_link'> | null>(null)
  const [settings, setSettings] = useState<StudioSettings | null>(null)
  const [err, setErr] = useState<string | null>(null)
  useEffect(() => {
    api.invoice(studio.id, id).then((i) => { setInv(i); setDraft({ issue_date: i.issue_date, due_date: i.due_date, lines: i.lines, vat_rate: i.vat_rate, notes: i.notes, payment_link: i.payment_link }) })
    api.settings(studio.id).then(setSettings)
  }, [studio.id, id])
  const editable = inv?.status === 'draft'
  const save = useAutosave(draft, (v) => api.saveInvoice(studio.id, id, v).then(setInv), editable)
  if (!inv || !draft) return null

  const setLine = (i: number, k: 'description' | 'unit_price' | 'quantity', v: string) =>
    setDraft({
      ...draft,
      lines: draft.lines.map((l, j) => (j !== i ? l : { ...l, [k]: k === 'description' ? v : Math.round((parseFloat(v.replace(',', '.')) || 0) * 100) })),
    })
  const act = (p: Promise<Invoice>) => { setErr(null); p.then(setInv, (e) => setErr(e.message)) }
  const status = inv.overdue ? ['En retard', 'red'] : inv.status === 'sent' && inv.paid > 0 ? ['Partiellement payée', 'amber'] : INVOICE_STATUS[inv.status]

  return (
    <>
      <div className="row no-print" style={{ alignItems: 'center', marginBottom: 16, flex: 'none' }}>
        <button className="btn ghost sm" style={{ flex: 'none' }} onClick={() => navigate(`/clients/${client.id}/factures`)}><ArrowLeft size={13} />Factures</button>
        <span className={`badge ${status[1]}`} style={{ flex: 'none' }}>{status[0]}</span>
        <span className="faint small">{editable ? (save.state === 'saving' ? 'Enregistrement…' : save.state === 'saved' ? 'Enregistré' : '') : ''}</span>
        <div style={{ flex: 1 }} />
        {inv.status !== 'draft' && <button className="btn sm" style={{ flex: 'none' }} onClick={() => copyLink(`/i/${inv.token}`)}>Copier le lien client</button>}
        {inv.status === 'sent' && <button className="btn sm" style={{ flex: 'none' }} onClick={() => act(api.markPaid(studio.id, inv.id))}>Marquer payée</button>}
        <a className="btn sm" style={{ flex: 'none', textDecoration: 'none' }} href={`/api/studios/${studio.id}/invoices/${inv.id}/pdf`} download><Download size={13} />{inv.status === 'draft' ? 'Aperçu PDF' : 'PDF'}</a>
      </div>
      {(err || save.error) && <p className="error" style={{ marginBottom: 12 }}>{err ?? save.error}</p>}
      <div className="editor">
        <div className="editor-form">
          {editable ? (
            <>
              <div className="row">
                <label className="field"><span>Émise le</span><input className="input" type="date" value={draft.issue_date} onChange={(e) => setDraft({ ...draft, issue_date: e.target.value })} /></label>
                <label className="field"><span>Échéance</span><input className="input" type="date" value={draft.due_date} onChange={(e) => setDraft({ ...draft, due_date: e.target.value })} /></label>
              </div>
              <div className="field">
                <span>Lignes</span>
                <div className="line-edit faint small"><span>Description</span><span>Qté</span><span>Prix HT (€)</span><span /></div>
                {draft.lines.map((l, i) => (
                  <div key={i} className="line-edit">
                    <input className="input" placeholder="Création du logo" value={l.description} onChange={(e) => setLine(i, 'description', e.target.value)} />
                    <input className="input" defaultValue={l.quantity / 100} onChange={(e) => setLine(i, 'quantity', e.target.value)} />
                    <input className="input" defaultValue={l.unit_price / 100} onChange={(e) => setLine(i, 'unit_price', e.target.value)} />
                    <button className="icon-btn" title="Supprimer" onClick={() => setDraft({ ...draft, lines: draft.lines.filter((_, j) => j !== i) })}><Trash2 size={14} /></button>
                  </div>
                ))}
                <button className="btn" onClick={() => setDraft({ ...draft, lines: [...draft.lines, { description: '', unit_price: 0, quantity: 100 }] })}><Plus size={13} />Ajouter une ligne</button>
              </div>
              <label className="field">
                <span>TVA</span>
                <select className="select" value={draft.vat_rate} onChange={(e) => setDraft({ ...draft, vat_rate: Number(e.target.value) })}>
                  <option value={2000}>20 %</option><option value={1000}>10 %</option><option value={550}>5,5 %</option><option value={0}>Non applicable (franchise en base)</option>
                </select>
              </label>
              <label className="field"><span>Lien de paiement (facultatif)</span><input className="input" placeholder="https://…" value={draft.payment_link ?? ''} onChange={(e) => setDraft({ ...draft, payment_link: e.target.value })} /></label>
              <label className="field"><span>Conditions</span><textarea className="textarea" rows={3} value={draft.notes} onChange={(e) => setDraft({ ...draft, notes: e.target.value })} /></label>
              {!settings?.siret && <p className="muted small">Avant de publier, renseignez les mentions légales du studio dans <button className="link" style={{ textDecoration: 'underline' }} onClick={() => navigate('/reglages')}>Réglages</button>.</p>}
              <button className="btn primary" onClick={() => act(api.publishInvoice(studio.id, inv.id))}>Publier la facture</button>
              <p className="faint small">À la publication, la facture reçoit le numéro suivant et ne peut plus être modifiée.</p>
            </>
          ) : (
            <>
              <div className="card sec-edit"><p className="muted small">Facture {inv.number}, {inv.status === 'paid' ? 'payée' : 'envoyée'}. Total {euros(inv.totals.total)}.</p></div>
              <PaymentsPanel key={`${inv.status}-${inv.paid}`} studioId={studio.id} invoice={inv} onChange={() => api.invoice(studio.id, id).then(setInv)} />
            </>
          )}
        </div>
        <div className="editor-preview"><InvoicePage inv={{ ...inv, ...draft }} studio={settings} clientName={client.name} clientAddress={client.billing_address} /></div>
      </div>
    </>
  )
}

// ---------- Réglages du studio (mentions légales) ----------

export function SettingsPage({ studio }: { studio: Studio }) {
  const [v, setV] = useState<StudioSettings | null>(null)
  const [msg, setMsg] = useState<string | null>(null)
  useEffect(() => { api.settings(studio.id).then(setV) }, [studio.id])
  if (!v) return null
  const f = (k: keyof StudioSettings, label: string, ph = '') => (
    <label className="field"><span>{label}</span><input className="input" placeholder={ph} value={v[k] ?? ''} onChange={(e) => setV({ ...v, [k]: e.target.value })} /></label>
  )
  return (
    <div className="page"><div className="page-narrow" style={{ maxWidth: 640 }}>
      <h2 style={{ marginBottom: 4 }}>Identité et mentions légales</h2>
      <p className="muted small" style={{ marginBottom: 16 }}>Elles apparaissent sur vos factures et vos contrats.</p>
      <form className="card sec-edit" style={{ padding: 16, gap: 12 }} onSubmit={(e) => { e.preventDefault(); api.saveSettings(studio.id, v).then((n) => { setV(n); setMsg('Enregistré') }, (e) => setMsg(e.message)) }}>
        <div className="settings-grid">
          {f('name', 'Nom du studio')}
          {f('legal_name', 'Raison sociale', 'Atelier Nord SAS')}
        </div>
        {f('address', 'Adresse', '12 rue des Arts, 69001 Lyon')}
        <div className="settings-grid">
          {f('siret', 'SIRET', '123 456 789 00012')}
          {f('vat_number', 'N° de TVA intracommunautaire', 'FR12 123456789')}
          {f('iban', 'IBAN')}
          {f('bic', 'BIC')}
        </div>
        <div className="row" style={{ alignItems: 'center' }}><button className="btn primary" style={{ flex: 'none' }}>Enregistrer</button><span className="muted small">{msg}</span></div>
      </form>
      <StripeSettings studio={studio} />
    </div></div>
  )
}

/** Paiement par carte : clés Stripe du studio et adresse du webhook. */
function StripeSettings({ studio }: { studio: Studio }) {
  const [cfg, setCfg] = useState<StripeConfig | null>(null)
  const [key, setKey] = useState('')
  const [wh, setWh] = useState('')
  const [msg, setMsg] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  useEffect(() => { api.stripe(studio.id).then(setCfg) }, [studio.id])
  if (!cfg) return null
  const save = () => {
    setBusy(true); setMsg(null)
    api.saveStripe(studio.id, { secret_key: key || undefined, webhook_secret: wh || undefined })
      .then((c) => { setCfg(c); setKey(''); setWh(''); setMsg('Enregistré') }, (e) => setMsg(e.message))
      .finally(() => setBusy(false))
  }
  return (
    <>
      <h2 style={{ margin: '32px 0 4px' }}>Paiement en ligne</h2>
      <p className="muted small" style={{ marginBottom: 16 }}>Avec Stripe, vos clients règlent leurs factures par carte depuis leur lien. L'argent arrive sur votre compte Stripe et la facture se met à jour toute seule.</p>
      <div className="card sec-edit" style={{ padding: 16, gap: 12 }}>
        <div className="row" style={{ alignItems: 'center', gap: 8 }}>
          <span className={`badge ${cfg.enabled ? 'green' : cfg.key_hint ? 'amber' : ''}`} style={{ flex: 'none' }}>{cfg.enabled ? 'Activé' : cfg.key_hint ? 'Webhook manquant' : 'Désactivé'}</span>
          {cfg.key_hint && <span className="faint small mono">{cfg.key_hint}</span>}
          {cfg.test_mode && <span className="badge blue" style={{ flex: 'none' }}>Mode test</span>}
        </div>
        <label className="field"><span>Clé secrète</span><input className="input" type="password" autoComplete="off" placeholder={cfg.key_hint ? 'Laisser vide pour garder la clé actuelle' : 'sk_live_…'} value={key} onChange={(e) => setKey(e.target.value)} /></label>
        <label className="field">
          <span>Adresse du webhook</span>
          <div className="row" style={{ gap: 8 }}>
            <input className="input mono" readOnly value={cfg.webhook_url} onFocus={(e) => e.target.select()} />
            <button type="button" className="btn" style={{ flex: 'none' }} onClick={() => navigator.clipboard.writeText(cfg.webhook_url).then(() => setMsg('Adresse copiée'))}>Copier</button>
          </div>
          <small className="faint">Dans Stripe, Développeurs, Webhooks : ajoutez cette adresse avec les événements checkout.session.completed et checkout.session.async_payment_succeeded.</small>
        </label>
        <label className="field"><span>Secret de signature du webhook</span><input className="input" type="password" autoComplete="off" placeholder={cfg.webhook_configured ? 'Laisser vide pour garder le secret actuel' : 'whsec_…'} value={wh} onChange={(e) => setWh(e.target.value)} /></label>
        <div className="row" style={{ alignItems: 'center' }}>
          <button className="btn primary" style={{ flex: 'none' }} disabled={busy || (!key && !wh)} onClick={save}>{busy ? 'Vérification…' : 'Enregistrer'}</button>
          {cfg.key_hint && <button className="btn ghost" style={{ flex: 'none' }} onClick={() => api.disableStripe(studio.id).then(setCfg)}>Désactiver</button>}
          <span className="muted small">{msg}</span>
        </div>
      </div>
    </>
  )
}
