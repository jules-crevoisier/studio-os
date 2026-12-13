import { ArrowDown, ArrowUp, ChevronLeft, Copy, MoreHorizontal, Plus, Star, Trash2, Workflow, X } from 'lucide-react'
import { useEffect, useState } from 'react'
import { api, type FormTemplate, type ProcessDefinition, type ProcessTemplate, type Studio, type StepTrigger, type TemplateStep } from '../api'
import { navigate } from '../router'
import { useAutosave } from './Paperwork'

export const STEP_KINDS: Record<string, string> = {
  form: 'Questionnaire',
  call: 'Appel ou réunion',
  proposal: 'Proposition',
  contract: 'Contrat',
  invoice: 'Facture',
  onboarding: 'Onboarding',
  document: 'Document',
  moodboard: 'Moodboard',
  review: 'Round de feedback',
  approval: 'Validation',
  delivery: 'Livraison',
  task: 'Tâche',
}

const plural = (n: number, w: string) => `${n} ${w}${n > 1 ? 's' : ''}`

export function ProcessList({ studio }: { studio: Studio }) {
  const [templates, setTemplates] = useState<ProcessTemplate[]>([])
  const [menu, setMenu] = useState<string | null>(null)
  const [err, setErr] = useState<string | null>(null)
  useEffect(() => { api.templates(studio.id).then(setTemplates) }, [studio.id])
  useEffect(() => {
    if (!menu) return
    const close = () => setMenu(null)
    window.addEventListener('click', close)
    return () => window.removeEventListener('click', close)
  }, [menu])
  const create = (from?: string) => api.createTemplate(studio.id, from).then((t) => navigate(`/process/${t.id}`), (e) => setErr(e.message))
  return (
    <div className="page">
      <div className="page-narrow">
        <div className="row" style={{ alignItems: 'center', marginBottom: 16 }}>
          <div className="segmented" style={{ flex: 'none' }}>
            <button className="on">Projets</button>
            <button disabled title="Bientôt disponible">Abonnements</button>
          </div>
          <div style={{ flex: 1 }} />
          <button className="btn sm" style={{ flex: 'none' }} onClick={() => create()}><Plus size={13} />Nouveau process</button>
        </div>
        {err && <p className="error" style={{ marginBottom: 12 }}>{err}</p>}
        <div className="card list-rows">
          {templates.map((t) => (
            <div key={t.id} className="list-row" role="button" tabIndex={0} onClick={() => navigate(`/process/${t.id}`)}>
              <Workflow size={15} className="muted" />
              <span style={{ flex: 1 }}>{t.name}</span>
              <span className="muted small">{plural(t.stages.length, 'phase')} · {plural(t.steps.length, 'étape')}{t.projects ? ` · ${plural(t.projects, 'projet')}` : ''}</span>
              {t.builtin && <span className="badge">Modèle</span>}
              {t.is_default && <span className="badge blue"><Star size={10} />Par défaut</span>}
              <span className="menu-anchor" onClick={(e) => e.stopPropagation()}>
                <button className="icon-btn" title="Plus" onClick={() => setMenu(menu === t.id ? null : t.id)}><MoreHorizontal size={14} /></button>
                {menu === t.id && (
                  <div className="menu">
                    <button onClick={() => { setMenu(null); create(t.id) }}><Copy size={12} />Dupliquer</button>
                    {!t.is_default && <button onClick={() => { setMenu(null); api.defaultTemplate(studio.id, t.id).then(setTemplates) }}><Star size={12} />Utiliser par défaut</button>}
                    {!t.builtin && <button className="danger" onClick={() => { setMenu(null); if (confirm(`Supprimer « ${t.name} » ? Les projets déjà lancés ne changent pas.`)) api.deleteTemplate(studio.id, t.id).then(setTemplates) }}><Trash2 size={12} />Supprimer</button>}
                  </div>
                )}
              </span>
            </div>
          ))}
        </div>
        <p className="faint small" style={{ marginTop: 12 }}>Les modèles fournis ne se modifient pas : dupliquez-en un pour l'adapter. Chaque projet garde la version du process en vigueur à son lancement.</p>
      </div>
    </div>
  )
}

const newKey = () => `e_${Math.random().toString(36).slice(2, 8)}`

function triggerLabel(t: StepTrigger, steps: TemplateStep[]) {
  const names = (keys: string[]) => keys.map((k) => steps.find((s) => s.key === k)?.title ?? k).join(', ')
  if (t.type === 'manual') return 'Débloquée à la main'
  if (!t.steps.length) return t.type === 'delay' && t.days ? `${t.days} j après le lancement` : 'Dès le lancement'
  return t.type === 'delay' ? `${t.days} j après : ${names(t.steps)}` : `Après : ${names(t.steps)}`
}

export function ProcessDetail({ studio, id }: { studio: Studio; id: string }) {
  const [t, setT] = useState<ProcessTemplate | null>(null)
  const [draft, setDraft] = useState<ProcessDefinition | null>(null)
  const [phase, setPhase] = useState(0)
  const [open, setOpen] = useState<string | null>(null)
  const [forms, setForms] = useState<FormTemplate[]>([])
  useEffect(() => {
    api.templates(studio.id).then((all) => {
      const x = all.find((x) => x.id === id) ?? null
      setT(x)
      if (x) setDraft({ name: x.name, stages: x.stages, steps: x.steps })
    })
    api.formTemplates().then(setForms)
  }, [studio.id, id])
  const editable = !!t && !t.builtin
  const save = useAutosave(draft, (v) => api.saveTemplate(studio.id, id, v), editable)
  if (!t || !draft) return <div className="page muted">Chargement…</div>

  const stage = draft.stages[Math.min(phase, draft.stages.length - 1)]
  const set = (d: Partial<ProcessDefinition>) => setDraft({ ...draft, ...d })
  const setStep = (key: string, patch: Partial<TemplateStep>) => set({ steps: draft.steps.map((s) => (s.key === key ? { ...s, ...patch } : s)) })
  const addStep = (audience: 'client' | 'studio') => {
    const inStage = draft.steps.filter((s) => s.stage === stage)
    const prev = inStage[inStage.length - 1] ?? draft.steps[draft.steps.length - 1]
    const step: TemplateStep = {
      key: newKey(), title: audience === 'client' ? 'Nouvelle étape' : 'Nouvelle tâche', stage,
      kind: audience === 'client' ? 'approval' : 'task', audience,
      trigger: { type: 'after', steps: prev ? [prev.key] : [] },
    }
    const lastIdx = draft.steps.lastIndexOf(inStage[inStage.length - 1])
    const steps = [...draft.steps]
    steps.splice(lastIdx >= 0 ? lastIdx + 1 : steps.length, 0, step)
    set({ steps })
    setOpen(step.key)
  }
  const removeStep = (key: string) => set({
    steps: draft.steps.filter((s) => s.key !== key).map((s) => (s.trigger.type === 'manual' ? s : { ...s, trigger: { ...s.trigger, steps: s.trigger.steps.filter((k) => k !== key) } })),
  })
  const moveStep = (key: string, dir: -1 | 1) => {
    const same = draft.steps.filter((s) => s.stage === stage)
    const i = same.findIndex((s) => s.key === key)
    const other = same[i + dir]
    if (!other) return
    const steps = [...draft.steps]
    const a = steps.findIndex((s) => s.key === key), b = steps.findIndex((s) => s.key === other.key)
    ;[steps[a], steps[b]] = [steps[b], steps[a]]
    set({ steps })
  }
  const renameStage = (name: string) => set({
    stages: draft.stages.map((s) => (s === stage ? name : s)),
    steps: draft.steps.map((s) => (s.stage === stage ? { ...s, stage: name } : s)),
  })
  const addStage = () => {
    let n = 'Nouvelle phase', i = 2
    while (draft.stages.includes(n)) n = `Nouvelle phase ${i++}`
    set({ stages: [...draft.stages, n] })
    setPhase(draft.stages.length)
  }
  const removeStage = () => {
    const count = draft.steps.filter((s) => s.stage === stage).length
    if (draft.stages.length <= 1) return
    if (count && !confirm(`Supprimer la phase « ${stage} » et ses ${plural(count, 'étape')} ?`)) return
    let d = { ...draft }
    for (const s of draft.steps.filter((s) => s.stage === stage)) {
      d = { ...d, steps: d.steps.filter((x) => x.key !== s.key).map((x) => (x.trigger.type === 'manual' ? x : { ...x, trigger: { ...x.trigger, steps: x.trigger.steps.filter((k) => k !== s.key) } })) }
    }
    setDraft({ ...d, stages: d.stages.filter((s) => s !== stage) })
    setPhase(Math.max(0, phase - 1))
  }
  const moveStage = (dir: -1 | 1) => {
    const i = draft.stages.indexOf(stage), j = i + dir
    if (j < 0 || j >= draft.stages.length) return
    const stages = [...draft.stages]
    ;[stages[i], stages[j]] = [stages[j], stages[i]]
    set({ stages })
    setPhase(j)
  }

  const steps = draft.steps.filter((s) => s.stage === stage)
  const col = (audience: 'client' | 'studio') => {
    const list = steps.filter((s) => s.audience === audience)
    return (
      <div>
        <div className="panel-title">{audience === 'client' ? 'Étapes client' : 'Tâches du studio'}</div>
        {list.map((s) => (
          <div key={s.key}>
            <div className={`item process-item ${open === s.key ? 'on' : ''}`} role="button" tabIndex={0} onClick={() => setOpen(open === s.key ? null : s.key)}>
              <span className="check" />
              <div className="t">{s.title}<small>{STEP_KINDS[s.kind] ?? s.kind} · {triggerLabel(s.trigger, draft.steps)}</small></div>
              {editable && (
                <span className="row-actions" onClick={(e) => e.stopPropagation()}>
                  <button className="icon-btn" title="Monter" onClick={() => moveStep(s.key, -1)}><ArrowUp size={13} /></button>
                  <button className="icon-btn" title="Descendre" onClick={() => moveStep(s.key, 1)}><ArrowDown size={13} /></button>
                </span>
              )}
            </div>
            {open === s.key && <StepEditor step={s} all={draft.steps} stages={draft.stages} forms={forms} editable={editable}
              onChange={(p) => setStep(s.key, p)} onRemove={() => { removeStep(s.key); setOpen(null) }} onClose={() => setOpen(null)} />}
          </div>
        ))}
        {!list.length && <div className="item faint">Aucune</div>}
        {editable && <button className="item add-item" onClick={() => addStep(audience)}><Plus size={13} />{audience === 'client' ? 'Ajouter une étape client' : 'Ajouter une tâche'}</button>}
      </div>
    )
  }

  return (
    <div className="page">
      <div className="row" style={{ alignItems: 'center', marginBottom: 16, gap: 10 }}>
        <button className="link" onClick={() => navigate('/process')} style={{ display: 'flex', alignItems: 'center', gap: 4, flex: 'none' }}><ChevronLeft size={14} />Process</button>
        {editable
          ? <input className="input title-input" value={draft.name} onChange={(e) => set({ name: e.target.value })} aria-label="Nom du process" />
          : <h2 style={{ flex: 'none' }}>{draft.name}</h2>}
        {t.builtin && <span className="badge" style={{ flex: 'none' }}>Modèle</span>}
        <span className="faint small" style={{ flex: 1 }}>{editable ? (save.state === 'saving' ? 'Enregistrement…' : save.state === 'saved' ? 'Enregistré' : '') : ''}</span>
        <button className="btn sm" style={{ flex: 'none' }} onClick={() => api.createTemplate(studio.id, id).then((n) => navigate(`/process/${n.id}`))}><Copy size={13} />Dupliquer</button>
      </div>
      {save.error && <p className="error" style={{ marginBottom: 12 }}>{save.error}</p>}
      {t.builtin && <p className="muted small" style={{ marginBottom: 16 }}>Modèle fourni avec l'app, en lecture seule. Dupliquez-le pour changer les phases, les étapes et leurs déclencheurs.</p>}
      {!t.builtin && t.projects > 0 && <p className="faint small" style={{ marginBottom: 16 }}>{plural(t.projects, 'projet')} lancé{t.projects > 1 ? 's' : ''} avec ce process garde{t.projects > 1 ? 'nt' : ''} sa version ; vos changements valent pour les prochains projets.</p>}
      <div className="process-grid">
        <div className="phase-list">
          {draft.stages.map((s, i) => {
            const st = draft.steps.filter((x) => x.stage === s)
            const ni = st.filter((x) => x.audience === 'client').length
            return (
              <div key={i}>
                {i > 0 && <div className="phase-gap" />}
                <button className={`phase-card ${s === stage ? 'on' : ''}`} style={{ width: '100%' }} onClick={() => { setPhase(i); setOpen(null) }}>
                  <span className="num">{i + 1}</span>
                  <span><strong>{s || 'Sans nom'}</strong><small>{plural(ni, 'étape')} client, {plural(st.length - ni, 'tâche')}</small></span>
                </button>
              </div>
            )
          })}
          {editable && <><div className="phase-gap" /><button className="phase-card add" onClick={addStage}><Plus size={14} />Ajouter une phase</button></>}
        </div>
        <div className="card panel">
          <div className="panel-title" style={{ height: 48, gap: 10, color: 'var(--text)' }}>
            <span className="num">{draft.stages.indexOf(stage) + 1}</span>
            {editable ? <input className="input bare" value={stage} onChange={(e) => renameStage(e.target.value)} aria-label="Nom de la phase" /> : <h2>{stage}</h2>}
            {editable && (
              <span style={{ display: 'flex', gap: 2, marginLeft: 'auto' }}>
                <button className="icon-btn" title="Phase précédente" onClick={() => moveStage(-1)}><ArrowUp size={13} /></button>
                <button className="icon-btn" title="Phase suivante" onClick={() => moveStage(1)}><ArrowDown size={13} /></button>
                <button className="icon-btn" title="Supprimer la phase" disabled={draft.stages.length <= 1} onClick={removeStage}><Trash2 size={13} /></button>
              </span>
            )}
          </div>
          <div className="panel-cols">{col('client')}{col('studio')}</div>
        </div>
      </div>
    </div>
  )
}

function StepEditor({ step, all, stages, forms, editable, onChange, onRemove, onClose }: {
  step: TemplateStep; all: TemplateStep[]; stages: string[]; forms: FormTemplate[]; editable: boolean
  onChange: (p: Partial<TemplateStep>) => void; onRemove: () => void; onClose: () => void
}) {
  const tr = step.trigger
  const deps = tr.type === 'manual' ? [] : tr.steps
  const setType = (type: StepTrigger['type']) =>
    onChange({ trigger: type === 'manual' ? { type } : type === 'after' ? { type, steps: deps } : { type, steps: deps, days: tr.type === 'delay' ? tr.days : 7 } })
  const toggleDep = (k: string) => {
    if (tr.type === 'manual') return
    const steps = deps.includes(k) ? deps.filter((x) => x !== k) : [...deps, k]
    onChange({ trigger: { ...tr, steps } })
  }
  return (
    <div className="step-editor" onClick={(e) => e.stopPropagation()}>
      <fieldset disabled={!editable} style={{ display: 'contents' }}>
        <div className="row" style={{ gap: 8 }}>
          <label className="field" style={{ flex: 2 }}><span>Titre</span><input className="input" value={step.title} onChange={(e) => onChange({ title: e.target.value })} autoFocus={editable} /></label>
          <label className="field" style={{ flex: 1 }}><span>Type</span>
            <select className="input" value={step.kind} onChange={(e) => onChange({ kind: e.target.value, form: e.target.value === 'form' ? (step.form ?? forms[0]?.id) : undefined })}>
              {Object.entries(STEP_KINDS).map(([k, v]) => <option key={k} value={k}>{v}</option>)}
            </select>
          </label>
        </div>
        <div className="row" style={{ gap: 8 }}>
          <label className="field" style={{ flex: 1 }}><span>Qui agit</span>
            <select className="input" value={step.audience} onChange={(e) => onChange({ audience: e.target.value as 'client' | 'studio' })}>
              <option value="client">Le client</option><option value="studio">Le studio</option>
            </select>
          </label>
          <label className="field" style={{ flex: 1 }}><span>Phase</span>
            <select className="input" value={step.stage} onChange={(e) => onChange({ stage: e.target.value })}>
              {stages.map((s) => <option key={s} value={s}>{s}</option>)}
            </select>
          </label>
          {step.kind === 'form' && (
            <label className="field" style={{ flex: 1 }}><span>Questionnaire</span>
              <select className="input" value={step.form ?? ''} onChange={(e) => onChange({ form: e.target.value })}>
                {forms.map((f) => <option key={f.id} value={f.id}>{f.title}</option>)}
              </select>
            </label>
          )}
        </div>
        <div className="field">
          <span>Déclenchement</span>
          <div className="row" style={{ gap: 8, alignItems: 'center' }}>
            <select className="input" style={{ flex: 'none', width: 'auto' }} value={tr.type} onChange={(e) => setType(e.target.value as StepTrigger['type'])}>
              <option value="after">Dès que ces étapes sont terminées</option>
              <option value="delay">Quelques jours après ces étapes</option>
              <option value="manual">À la main</option>
            </select>
            {tr.type === 'delay' && <><input className="input" type="number" min={0} max={365} style={{ width: 80, flex: 'none' }} value={tr.days} onChange={(e) => onChange({ trigger: { ...tr, days: Math.max(0, Math.min(365, +e.target.value || 0)) } })} /><span className="muted small">jours</span></>}
          </div>
          {tr.type !== 'manual' && (
            <div className="dep-list">
              {stages.map((st) => {
                const list = all.filter((s) => s.stage === st && s.key !== step.key)
                if (!list.length) return null
                return (
                  <div key={st}>
                    <div className="menu-label">{st}</div>
                    {list.map((s) => (
                      <label key={s.key} className="dep"><input type="checkbox" checked={deps.includes(s.key)} onChange={() => toggleDep(s.key)} />{s.title}</label>
                    ))}
                  </div>
                )
              })}
              {!deps.length && <small className="faint">Aucune étape cochée : disponible dès le lancement du projet{tr.type === 'delay' && tr.days ? ` (après ${tr.days} j)` : ''}.</small>}
            </div>
          )}
        </div>
      </fieldset>
      <div className="row" style={{ gap: 8 }}>
        {editable && <button className="btn ghost sm danger" style={{ flex: 'none' }} onClick={onRemove}><Trash2 size={13} />Supprimer l'étape</button>}
        <div style={{ flex: 1 }} />
        <button className="btn sm" style={{ flex: 'none' }} onClick={onClose}><X size={13} />Fermer</button>
      </div>
    </div>
  )
}
