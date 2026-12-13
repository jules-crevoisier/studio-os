import { useState } from 'react'
import { api, type Me } from '../api'

const slugify = (s: string) =>
  s.toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g, '').replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '')

export function Login({ onLoggedIn }: { onLoggedIn: (m: Me) => void }) {
  const [mode, setMode] = useState<'login' | 'signup'>('login')
  const [step, setStep] = useState<'email' | 'code'>('email')
  const [f, setF] = useState({ email: '', code: '', name: '', studio: '' })
  const [err, setErr] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  const slug = slugify(f.studio)

  const run = (p: Promise<unknown>, next?: () => void) => {
    setErr(null)
    setBusy(true)
    p.then(() => next?.(), (e) => setErr(e.message)).finally(() => setBusy(false))
  }

  return (
    <div className="center">
      <form
        className="auth"
        onSubmit={(e) => {
          e.preventDefault()
          if (step === 'code') return run(api.verify(f.email, f.code).then(onLoggedIn))
          if (mode === 'signup') return run(api.signup({ studio_name: f.studio, slug, name: f.name, email: f.email }), () => setStep('code'))
          run(api.requestCode(f.email), () => setStep('code'))
        }}
      >
        <div className="mark-lg">S</div>
        {step === 'email' ? (
          <>
            <h1>{mode === 'login' ? 'Connexion à votre studio' : 'Créer votre studio'}</h1>
            {mode === 'signup' && (
              <>
                <input className="input" placeholder="Nom du studio" value={f.studio} onChange={(e) => setF({ ...f, studio: e.target.value })} />
                <input className="input" placeholder="Votre prénom" value={f.name} onChange={(e) => setF({ ...f, name: e.target.value })} />
              </>
            )}
            <input className="input" autoFocus type="email" placeholder="vous@studio.fr" value={f.email} onChange={(e) => setF({ ...f, email: e.target.value })} />
            <button className="btn primary block" disabled={busy || !f.email.includes('@') || (mode === 'signup' && (!slug || !f.name.trim()))}>
              Recevoir un code
            </button>
            <button type="button" className="link" onClick={() => setMode(mode === 'login' ? 'signup' : 'login')}>
              {mode === 'login' ? 'Pas encore de studio ? Créez-le' : "J'ai déjà un studio"}
            </button>
          </>
        ) : (
          <>
            <h1>Saisissez votre code</h1>
            <p className="muted small">Si un compte existe pour {f.email}, un code à 6 chiffres vient de partir.</p>
            <input className="input" autoFocus inputMode="numeric" maxLength={6} placeholder="000000" value={f.code} onChange={(e) => setF({ ...f, code: e.target.value.replace(/\D/g, '') })} />
            <button className="btn primary block" disabled={busy || f.code.length !== 6}>Se connecter</button>
            <button type="button" className="link" onClick={() => setStep('email')}>Changer d'e-mail</button>
          </>
        )}
        {err && <p className="error">{err}</p>}
      </form>
    </div>
  )
}
