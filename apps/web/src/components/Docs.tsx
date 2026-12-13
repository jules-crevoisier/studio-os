import type { Contract, Invoice, InvoiceLine, StudioSettings } from '../api'

export const euros = (cents: number) =>
  (cents / 100).toLocaleString('fr-FR', { style: 'currency', currency: 'EUR' })
export const frDate = (d: string | null) => (d ? new Date(d).toLocaleDateString('fr-FR') : '—')
export const lineAmount = (l: InvoiceLine) => Math.round((l.unit_price * l.quantity) / 100)

/** Page A4 du contrat, utilisée en aperçu (studio) et en lecture (client). */
export function ContractPage({ c, studioName, clientName }: { c: Pick<Contract, 'title' | 'effective_date' | 'sections' | 'studio_signer' | 'studio_signed_at' | 'client_signer' | 'client_signed_at' | 'version'>; studioName: string; clientName: string }) {
  return (
    <article className="a4">
      <h1>{c.title || 'Contrat'}</h1>
      <p className="a4-meta">Entre {studioName} et {clientName} · en vigueur le {frDate(c.effective_date)}{c.version > 1 ? ` · version ${c.version}` : ''}</p>
      {c.sections.map((s, i) => (
        <section key={i}>
          <h2>{i + 1}. {s.title}</h2>
          {s.body.split('\n').map((p, j) => <p key={j}>{p}</p>)}
        </section>
      ))}
      <div className="a4-signs">
        <div><small>Pour le studio</small><strong>{c.studio_signer ?? '—'}</strong><small>{c.studio_signed_at ? `Signé le ${new Date(c.studio_signed_at).toLocaleString('fr-FR')}` : 'Non signé'}</small></div>
        <div><small>Pour le client</small><strong>{c.client_signer ?? '—'}</strong><small>{c.client_signed_at ? `Signé le ${new Date(c.client_signed_at).toLocaleString('fr-FR')}` : 'Non signé'}</small></div>
      </div>
    </article>
  )
}

/** Page A4 de la facture avec les mentions obligatoires. */
export function InvoicePage({ inv, studio, clientName, clientAddress }: { inv: Pick<Invoice, 'number' | 'issue_date' | 'due_date' | 'lines' | 'vat_rate' | 'notes' | 'payment_link'> & { totals?: Invoice['totals'] }; studio: StudioSettings | null; clientName: string; clientAddress?: string | null }) {
  const subtotal = inv.lines.reduce((a, l) => a + lineAmount(l), 0)
  const vat = Math.round((subtotal * inv.vat_rate) / 10000)
  return (
    <article className="a4">
      <div className="a4-head">
        <div>
          <strong>{studio?.legal_name || studio?.name || 'Votre studio'}</strong>
          <p>{studio?.address ?? 'Adresse du studio'}</p>
          {studio?.siret && <p>SIRET {studio.siret}</p>}
          {studio?.vat_number && <p>TVA {studio.vat_number}</p>}
        </div>
        <div style={{ textAlign: 'right' }}>
          <h1>Facture {inv.number ?? '(brouillon)'}</h1>
          <p>Émise le {frDate(inv.issue_date)}</p>
          <p>Échéance le {frDate(inv.due_date)}</p>
        </div>
      </div>
      <div className="a4-to"><small>Facturé à</small><strong>{clientName}</strong>{clientAddress && <p>{clientAddress}</p>}</div>
      <table className="a4-table">
        <thead><tr><th>Description</th><th>Qté</th><th>Prix unitaire HT</th><th>Montant HT</th></tr></thead>
        <tbody>
          {inv.lines.map((l, i) => (
            <tr key={i}><td>{l.description || '—'}</td><td>{(l.quantity / 100).toLocaleString('fr-FR')}</td><td>{euros(l.unit_price)}</td><td>{euros(lineAmount(l))}</td></tr>
          ))}
        </tbody>
      </table>
      <div className="a4-totals">
        <div><span>Total HT</span><span>{euros(subtotal)}</span></div>
        <div><span>TVA {(inv.vat_rate / 100).toLocaleString('fr-FR')} %</span><span>{euros(vat)}</span></div>
        <div className="grand"><span>Total TTC</span><span>{euros(subtotal + vat)}</span></div>
      </div>
      {inv.vat_rate === 0 && <p className="a4-small">TVA non applicable, art. 293 B du CGI.</p>}
      <div className="a4-pay">
        {studio?.iban && <p>Virement : IBAN {studio.iban}{studio.bic ? ` · BIC ${studio.bic}` : ''}</p>}
        {inv.payment_link && <p>Paiement en ligne : {inv.payment_link}</p>}
        {inv.notes && <p className="a4-small">{inv.notes}</p>}
      </div>
    </article>
  )
}
