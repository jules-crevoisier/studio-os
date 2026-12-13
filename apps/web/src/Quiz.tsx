import { useEffect, useMemo, useState } from 'react'

type Choice = { id: string; label: string; image?: string }
type Kind =
  | { type: 'short_text' | 'long_text' | 'email' | 'url' }
  | { type: 'single_choice'; options: Choice[] }
  | { type: 'multi_choice'; options: Choice[]; max?: number | null }
  | { type: 'image_choice'; options: Choice[]; multiple: boolean }
  | { type: 'scale'; min: number; max: number; low_label: string; high_label: string }
type Condition = { op: 'chose'; question: string; choice: string } | { op: 'answered'; question: string }
type Question = Kind & { id: string; label: string; help: string; required: boolean; show_if?: Condition }
type Form = { title: string; intro: string; sections: { title: string; questions: Question[] }[] }
type Answer = string | number | string[]
type Answers = Record<string, Answer>
type Score = { key: string; low: string; high: string; value: number }
type PublicForm = {
  studio_name: string
  client_name: string
  form: Form
  answers: Answers
  open: boolean
  submitted_at: string | null
}

const isEmpty = (a: Answer | undefined) =>
  a === undefined || (typeof a === 'string' && !a.trim()) || (Array.isArray(a) && a.length === 0)

function visible(q: Question, answers: Answers): boolean {
  const c = q.show_if
  if (!c) return true
  const a = answers[c.question]
  if (c.op === 'answered') return !isEmpty(a)
  return Array.isArray(a) ? a.includes(c.choice) : a === c.choice
}

export default function Quiz({ token }: { token: string }) {
  const [data, setData] = useState<PublicForm | null>(null)
  const [answers, setAnswers] = useState<Answers>({})
  const [section, setSection] = useState(0)
  const [errors, setErrors] = useState<Record<string, string>>({})
  const [status, setStatus] = useState<'idle' | 'saving' | 'saved' | 'done' | 'error'>('idle')
  const [scores, setScores] = useState<Score[] | null>(null)
  const [fatal, setFatal] = useState<string | null>(null)

  useEffect(() => {
    fetch(`/api/public/forms/${token}`)
      .then((r) => (r.ok ? r.json() : Promise.reject(new Error('Ce lien est invalide ou a expiré.'))))
      .then((d: PublicForm) => {
        setData(d)
        setAnswers(d.answers ?? {})
        if (d.submitted_at) setStatus('done')
      })
      .catch((e) => setFatal(e.message))
  }, [token])

  const sections = data?.form.sections ?? []
  const current = sections[section]
  const shown = useMemo(() => current?.questions.filter((q) => visible(q, answers)) ?? [], [current, answers])

  const save = (submit: boolean) => {
    setStatus('saving')
    return fetch(`/api/public/forms/${token}`, {
      method: 'PUT',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ answers, submit }),
    }).then(async (r) => {
      const body = await r.json()
      if (r.ok) {
        setStatus(submit ? 'done' : 'saved')
        if (body.profile) setScores(body.profile.scores)
        return
      }
      setStatus('error')
      if (body.details) {
        const errs: Record<string, string> = {}
        for (const e of body.details) errs[e.question] = e.message
        setErrors(errs)
        const first = sections.findIndex((s) => s.questions.some((q) => errs[q.id]))
        if (first >= 0) setSection(first)
      } else setFatal(body.error)
    })
  }

  const set = (id: string, v: Answer) => {
    setAnswers((a) => ({ ...a, [id]: v }))
    setErrors((e) => ({ ...e, [id]: '' }))
  }

  if (fatal) return <div className="center"><p className="error">{fatal}</p></div>
  if (!data) return <div className="center muted">Chargement…</div>
  if (!data.open)
    return <div className="center"><div className="auth"><h1>Bientôt disponible</h1><p className="muted">Ce questionnaire s'ouvrira à la prochaine étape de votre projet avec {data.studio_name}.</p></div></div>
  if (status === 'done')
    return (
      <div className="center">
        <div className="auth">
          
          <h1>Merci {data.client_name.split(' ')[0]} !</h1>
          <p className="muted">Vos réponses ont bien été envoyées à {data.studio_name}.</p>
          {scores && (
            <div className="dims">
              {scores.map((s) => (
                <div key={s.key} className="dim">
                  <span>{s.low}</span>
                  <div className="dim-bar"><i style={{ left: `${(s.value + 100) / 2}%` }} /></div>
                  <span>{s.high}</span>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    )

  const last = section === sections.length - 1
  return (
    <div className="quiz-page"><div className="quiz">
      <header className="quiz-head">
        <span className="eyebrow">{data.studio_name}</span>
        <h1>{data.form.title}</h1>
        {section === 0 && <p className="muted">{data.form.intro}</p>}
        <div className="segmented" style={{ alignSelf: 'flex-start', marginTop: 8 }}>
          {sections.map((s, i) => (
            <button key={s.title} className={i === section ? 'on' : ''} onClick={() => setSection(i)}>
              {s.title}
            </button>
          ))}
        </div>
      </header>

      {shown.map((q) => (
        <section key={q.id} className={`card question ${errors[q.id] ? 'has-error' : ''}`}>
          <label>{q.label}{q.required && <em> *</em>}</label>
          {q.help && <p className="muted">{q.help}</p>}
          <Field q={q} value={answers[q.id]} onChange={(v) => set(q.id, v)} />
          {errors[q.id] && <p className="error">{errors[q.id]}</p>}
        </section>
      ))}

      <footer className="quiz-foot">
        <button className="btn ghost" onClick={() => save(false)} disabled={status === 'saving'}>
          {status === 'saved' ? 'Brouillon enregistré' : 'Enregistrer et finir plus tard'}
        </button>
        <div>
          {section > 0 && <button className="btn" onClick={() => setSection(section - 1)}>Précédent</button>}{' '}
          {last ? (
            <button className="btn primary" onClick={() => save(true)} disabled={status === 'saving'}>Envoyer mes réponses</button>
          ) : (
            <button className="btn primary" onClick={() => { save(false); setSection(section + 1); window.scrollTo(0, 0) }}>Suivant</button>
          )}
        </div>
      </footer>
    </div></div>
  )
}

function Field({ q, value, onChange }: { q: Question; value: Answer | undefined; onChange: (v: Answer) => void }) {
  switch (q.type) {
    case 'short_text':
    case 'email':
    case 'url':
      return <input className="input" type={q.type === 'short_text' ? 'text' : q.type} value={(value as string) ?? ''} onChange={(e) => onChange(e.target.value)} />
    case 'long_text':
      return <textarea className="textarea" rows={4} value={(value as string) ?? ''} onChange={(e) => onChange(e.target.value)} />
    case 'scale': {
      const v = typeof value === 'number' ? value : null
      return (
        <div className="scale">
          <span>{q.low_label}</span>
          <div className="scale-dots">
            {Array.from({ length: q.max - q.min + 1 }, (_, i) => q.min + i).map((n) => (
              <button key={n} type="button" className={v === n ? 'on' : ''} onClick={() => onChange(n)} aria-label={String(n)} />
            ))}
          </div>
          <span>{q.high_label}</span>
        </div>
      )
    }
    case 'single_choice':
    case 'multi_choice':
    case 'image_choice': {
      const multiple = q.type === 'multi_choice' || (q.type === 'image_choice' && q.multiple)
      const max = q.type === 'multi_choice' ? q.max : null
      const selected = multiple ? ((value as string[]) ?? []) : value ? [value as string] : []
      const toggle = (id: string) => {
        if (!multiple) return onChange(id)
        if (selected.includes(id)) return onChange(selected.filter((s) => s !== id))
        if (max && selected.length >= max) return
        onChange([...selected, id])
      }
      return (
        <div className={q.type === 'image_choice' ? 'choices tiles' : 'choices'}>
          {q.options.map((o) => (
            <button key={o.id} type="button" className={selected.includes(o.id) ? 'on' : ''} onClick={() => toggle(o.id)}>
              {o.image && <img src={o.image} alt="" />}
              {o.label}
            </button>
          ))}
        </div>
      )
    }
  }
}
