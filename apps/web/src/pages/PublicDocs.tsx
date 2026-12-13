import { CreditCard, Download } from 'lucide-react'
import { useEffect, useState } from 'react'
import type { Contract, Invoice, StudioSettings } from '../api'
import { ContractPage, InvoicePage, euros } from '../components/Docs'

type PubContract = Contract & { studio_name: string; client_name: string }
type PubInvoice = Invoice & { studio: StudioSettings; client_name: string; client_address: string | null; card_payment: boolean }

async function get<T>(url: string): Promise<T> {
  const r = await fetch(url)
  if (!r.ok) throw new Error('Ce lien est invalide ou a expiré.')
  return r.json()
}

/** Page client : lire et signer un contrat. */
export function PublicContract({ token }: { token: string }) {
  const [c, setC] = useState<PubContract | null>(null)
  const [name, setName] = useState('')
  const [accept, setAccept] = useState(false)
  const [err, setErr] = useState<string | null>(null)
  useEffect(() => { get<PubContract>(`/api/public/contracts/${token}`).then(setC, (e) => setErr(e.message)) }, [token])

  const sign = async () => {
    setErr(null)
    const r = await fetch(`/api/public/contracts/${token}/sign`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ name, accept }) })
    const body = await r.json()
    if (r.ok) setC(body)
    else setErr(body.error)
  }

  if (!c) return <div className="center"><p className={err ? 'error' : 'muted'}>{err ?? 'Chargement…'}</p></div>
  return (
    <div className="quiz-page">
      <div className="public-doc">
        <header className="no-print">
          <span className="faint small">{c.studio_name}</span>
          <h1>{c.status === 'signed' ? 'Contrat signé' : c.status === 'void' ? 'Contrat remplacé' : 'Votre contrat à signer'}</h1>
        </header>
        <ContractPage c={c} studioName={c.studio_name} clientName={c.client_name} />
        {c.status === 'sent' && (
          <div className="card sec-edit no-print" style={{ padding: 16 }}>
            <strong>Signer le contrat</strong>
            <input className="input" placeholder="Votre nom complet" value={name} onChange={(e) => setName(e.target.value)} />
            <label className="muted small" style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
              <input type="checkbox" checked={accept} onChange={(e) => setAccept(e.target.checked)} />
              J'ai lu le contrat et je l'accepte. Ma signature électronique a la même valeur qu'une signature manuscrite.
            </label>
            {err && <p className="error">{err}</p>}
            <button className="btn primary" disabled={!accept || name.trim().length < 2} onClick={sign}>Signer</button>
          </div>
        )}
        {c.status === 'void' && <p className="muted no-print">Une nouvelle version vous a été envoyée par {c.studio_name}.</p>}
        {c.status !== 'void' && <a className="btn no-print" style={{ textDecoration: 'none', alignSelf: 'flex-start' }} href={`/api/public/contracts/${token}/pdf`} download><Download size={13} />{c.status === 'signed' ? 'Télécharger le contrat signé (PDF)' : 'Télécharger le PDF'}</a>}
      </div>
    </div>
  )
}

/** Page client : consulter et payer une facture. */
export function PublicInvoice({ token }: { token: string }) {
  const [inv, setInv] = useState<PubInvoice | null>(null)
  const [err, setErr] = useState<string | null>(null)
  const [paying, setPaying] = useState(false)
  const returned = new URLSearchParams(location.search).get('paiement') === 'ok'
  useEffect(() => {
    const load = () => get<PubInvoice>(`/api/public/invoices/${token}`).then(setInv, (e) => setErr(e.message))
    load()
    // Retour de Stripe : le webhook peut arriver quelques secondes après.
    if (!returned) return
    const t = setInterval(load, 3000)
    const stop = setTimeout(() => clearInterval(t), 30000)
    return () => { clearInterval(t); clearTimeout(stop) }
  }, [token, returned])
  const payByCard = async () => {
    setPaying(true); setErr(null)
    const r = await fetch(`/api/public/invoices/${token}/checkout`, { method: 'POST' })
    const body = await r.json().catch(() => ({}))
    if (r.ok && typeof body.url === 'string') window.location.href = body.url
    else { setErr(body.error ?? 'Paiement indisponible'); setPaying(false) }
  }
  if (!inv) return <div className="center"><p className={err ? 'error' : 'muted'}>{err ?? 'Chargement…'}</p></div>
  return (
    <div className="quiz-page">
      <div className="public-doc">
        <header className="no-print">
          <span className="faint small">{inv.studio.legal_name || inv.studio.name}</span>
          <h1>Facture {inv.number} · {euros(inv.totals.total)}</h1>
          <p className="muted small">{inv.status === 'paid' ? 'Payée, merci !' : returned ? 'Paiement reçu, confirmation en cours…' : inv.overdue ? 'Échéance dépassée' : `À régler avant le ${new Date(inv.due_date).toLocaleDateString('fr-FR')}`}</p>
        </header>
        <InvoicePage inv={inv} studio={inv.studio} clientName={inv.client_name} clientAddress={inv.client_address} />
        <div className="row no-print" style={{ flex: 'none' }}>
          {inv.card_payment && inv.status === 'sent' && <button className="btn primary" style={{ flex: 'none' }} disabled={paying || returned} onClick={payByCard}><CreditCard size={13} />{paying ? 'Redirection…' : `Payer ${euros(inv.totals.total - inv.paid)} par carte`}</button>}
          {err && <span className="error small">{err}</span>}
          {inv.payment_link && inv.status === 'sent' && !inv.card_payment && <a className="btn primary" style={{ flex: 'none', textDecoration: 'none' }} href={inv.payment_link} target="_blank" rel="noreferrer">Payer en ligne</a>}
          <a className="btn" style={{ flex: 'none', textDecoration: 'none' }} href={`/api/public/invoices/${token}/pdf`} download><Download size={13} />Télécharger en PDF</a>
        </div>
      </div>
    </div>
  )
}
