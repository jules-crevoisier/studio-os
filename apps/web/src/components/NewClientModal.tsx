import { X } from 'lucide-react'
import { useEffect, useState } from 'react'
import { api, type ProcessTemplate, type Studio } from '../api'

export const CLIENT_COLORS = ['#ef4444', '#f97316', '#eab308', '#22c55e', '#14b8a6', '#3b82f6', '#6366f1', '#a855f7', '#ec4899', '#78716c']

/** Création d'un client en deux temps : qui il est, puis son premier projet. */
export function NewClientModal({ studio, onClose, onCreated }: { studio: Studio; onClose: () => void; onCreated: (clientId: string) => void }) {
  const [step, setStep] = useState<1 | 2>(1)
  const [templates, setTemplates] = useState<ProcessTemplate[]>([])
  const [c, setC] = useState({ name: '', email: '', color: CLIENT_COLORS[Math.floor(Math.random() * CLIENT_COLORS.length)] })
  const [p, setP] = useState({ name: '', template: '', start_date: '', end_date: '' })
  const [err, setErr] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)

  useEffect(() => {
    api.templates(studio.id).then((t) => {
      setTemplates(t)
      setP((p) => ({ ...p, template: t[0]?.id ?? '' }))
    })
  }, [])
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === 'Escape' && onClose()
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [onClose])

  const submit = async () => {
    setErr(null)
    setBusy(true)
    try {
      const client = await api.createClient(studio.id, { name: c.name.trim(), email: c.email.trim(), color: c.color })
      await api.createProject(studio.id, {
        client_id: client.id,
        name: p.name.trim(),
        template: p.template,
        start_date: p.start_date || undefined,
        end_date: p.end_date || undefined,
      })
      onCreated(client.id)
    } catch (e) {
      setErr((e as Error).message)
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="overlay" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <form
        className="modal"
        onSubmit={(e) => {
          e.preventDefault()
          if (step === 1) setStep(2)
          else submit()
        }}
      >
        <div className="modal-head">
          <h2>{step === 1 ? 'Nouveau client' : 'Son premier projet'}</h2>
          <button type="button" className="icon-btn" onClick={onClose} aria-label="Fermer"><X size={16} /></button>
        </div>

        {step === 1 ? (
          <>
            <div className="row" style={{ alignItems: 'flex-start' }}>
              <div className="logo-drop" style={{ background: c.color + '33', color: c.color, flex: 'none' }}>
                {c.name.trim().charAt(0).toUpperCase() || '?'}
              </div>
              <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
                <label className="field">
                  <span>Nom du client</span>
                  <input className="input" autoFocus placeholder="Atelier Lumen" value={c.name} onChange={(e) => setC({ ...c, name: e.target.value })} />
                </label>
                <label className="field">
                  <span>E-mail de contact</span>
                  <input className="input" type="email" placeholder="contact@lumen.fr" value={c.email} onChange={(e) => setC({ ...c, email: e.target.value })} />
                </label>
                <div className="swatches">
                  {CLIENT_COLORS.map((col) => (
                    <button key={col} type="button" aria-label={col} className={c.color === col ? 'on' : ''} style={{ background: col }} onClick={() => setC({ ...c, color: col })} />
                  ))}
                </div>
              </div>
            </div>
            <button className="btn primary block" disabled={!c.name.trim() || !c.email.includes('@')}>Continuer</button>
          </>
        ) : (
          <>
            <div className="segmented">
              <button type="button" className="on">Projet</button>
              <button type="button" disabled title="Bientôt disponible">Abonnement</button>
            </div>
            <label className="field">
              <span>Nom du projet</span>
              <input className="input" autoFocus placeholder="Identité de marque" value={p.name} onChange={(e) => setP({ ...p, name: e.target.value })} />
            </label>
            <label className="field">
              <span>Process</span>
              <select className="select" value={p.template} onChange={(e) => setP({ ...p, template: e.target.value })}>
                {templates.map((t) => <option key={t.id} value={t.id}>{t.name}</option>)}
              </select>
            </label>
            <div className="row">
              <label className="field"><span>Début</span><input className="input" type="date" value={p.start_date} onChange={(e) => setP({ ...p, start_date: e.target.value })} /></label>
              <label className="field"><span>Fin</span><input className="input" type="date" value={p.end_date} onChange={(e) => setP({ ...p, end_date: e.target.value })} /></label>
            </div>
            {err && <p className="error">{err}</p>}
            <div className="row">
              <button type="button" className="btn" onClick={() => setStep(1)} style={{ flex: 'none' }}>Retour</button>
              <button className="btn primary block" disabled={busy || !p.name.trim() || !p.template}>Créer le client</button>
            </div>
          </>
        )}
      </form>
    </div>
  )
}
