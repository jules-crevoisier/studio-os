import {
  ArrowDown, ArrowUp, Copy, Eye, Globe, Monitor, PenLine, Plus, Smartphone, Sparkles, Trash2, X,
} from 'lucide-react'
import { useEffect, useState } from 'react'
import { api, type BrandHub, type Client, type HubBlock, type HubDoc, type Studio } from '../api'
import { useGoogleFonts } from '../components/BoardView'
import { BrandHubView, HubBlockView } from '../components/BrandHubView'
import { EmptyState, Mock } from '../components/EmptyState'
import { useAutosave } from './Paperwork'

const FONTS = [
  'Inter', 'Inter Tight', 'Manrope', 'DM Sans', 'Work Sans', 'Outfit', 'Nunito Sans', 'IBM Plex Sans', 'Space Grotesk', 'Archivo',
  'Archivo Black', 'Bricolage Grotesque', 'Syne', 'Sora', 'Fraunces', 'Playfair Display', 'Cormorant Garamond', 'Source Serif 4',
  'Libre Caslon Text', 'DM Serif Display', 'Instrument Serif', 'EB Garamond',
]

const BLOCKS: { type: HubBlock['type']; label: string }[] = [
  { type: 'heading', label: 'Titre' }, { type: 'text', label: 'Texte' }, { type: 'quote', label: 'Citation' },
  { type: 'image', label: 'Image' }, { type: 'gallery', label: 'Galerie' }, { type: 'palette', label: 'Nuancier' },
  { type: 'type', label: 'Spécimen typo' }, { type: 'logos', label: 'Logos' }, { type: 'keywords', label: 'Mots-clés' },
  { type: 'scales', label: 'Personnalité' }, { type: 'do_dont', label: 'À faire / à éviter' }, { type: 'downloads', label: 'Téléchargements' },
  { type: 'divider', label: 'Séparateur' },
]

const uid = () => Math.random().toString(36).slice(2, 9)

function newBlock(type: HubBlock['type']): HubBlock {
  const id = uid()
  switch (type) {
    case 'heading': return { id, type, text: 'Nouveau titre' }
    case 'text': return { id, type, text: '' }
    case 'quote': return { id, type, text: '', author: '' }
    case 'image': return { id, type, url: '', caption: '' }
    case 'gallery': return { id, type, images: [] }
    case 'keywords': return { id, type, words: [] }
    case 'scales': return { id, type, items: [{ low: 'Classique', high: 'Moderne', value: 0 }] }
    case 'do_dont': return { id, type, dos: [], donts: [] }
    default: return { id, type } as HubBlock
  }
}

export function BrandHubPage({ studio, client }: { studio: Studio; client: Client }) {
  const [hub, setHub] = useState<BrandHub | null | undefined>(undefined)
  const [err, setErr] = useState<string | null>(null)
  useEffect(() => { api.brandHub(studio.id, client.id).then(setHub, () => setHub(null)) }, [studio.id, client.id])
  if (hub === undefined) return <p className="muted">Chargement…</p>
  if (hub === null) return (
    <EmptyState
      icon={<Sparkles size={14} />}
      kicker="Brand Hub"
      title="Le guide de marque, en ligne"
      text="Un premier jet se construit avec ce que le projet sait déjà : la direction choisie sur le moodboard, le profil du quiz, les images aimées. Vous le retouchez, puis vous le publiez."
      action={<>
        <button className="btn primary" onClick={() => api.createBrandHub(studio.id, client.id).then(setHub, (e) => setErr(e.message))}><Sparkles size={14} />Créer le Brand Hub</button>
        {err && <p className="error">{err}</p>}
      </>}
      cards={[
        { mock: <><Mock.Row label="01 Stratégie" /><Mock.Row label="02 Logo" /><Mock.Row label="03 Couleurs" pill="5" /></>, title: 'Des pages prêtes', text: 'Stratégie, logo, couleurs, typographie, photographie, fichiers.' },
        { mock: <div className="mock-swatches">{['#F2E8DA', '#C8553D', '#8C6E4A', '#2E4A3F', '#E9B872'].map((c) => <i key={c} style={{ background: c }} />)}</div>, title: 'Repris du moodboard', text: 'Palette et polices de la direction retenue par le client.' },
        { mock: <><Mock.Row label="Variables CSS" /><Mock.Row label="Fiche pour les IA" pill="md" /><Mock.Row label="Lien protégé" done /></>, title: 'Prêt à partager', text: 'Téléchargements, fiche pour les IA et lien public avec mot de passe.' },
      ]}
    />
  )
  return <Editor studio={studio} client={client} hub={hub} setHub={setHub} />
}

function Editor({ studio, client, hub, setHub }: { studio: Studio; client: Client; hub: BrandHub; setHub: (h: BrandHub) => void }) {
  const [draft, setDraft] = useState<{ brand_name: string; doc: HubDoc }>({ brand_name: hub.brand_name, doc: hub.doc })
  const [page, setPage] = useState(0)
  const [mode, setMode] = useState<'edit' | 'desktop' | 'mobile'>('edit')
  const [publishing, setPublishing] = useState(false)
  const [password, setPassword] = useState('')
  const [copied, setCopied] = useState(false)
  const [err, setErr] = useState<string | null>(null)
  const save = useAutosave(draft, (v) => api.saveBrandHub(studio.id, client.id, v).then(setHub), true)
  useGoogleFonts([draft.doc.styles.fonts.display, draft.doc.styles.fonts.body])

  const doc = draft.doc
  const p = doc.pages[Math.min(page, doc.pages.length - 1)]
  const setDoc = (d: HubDoc) => setDraft({ ...draft, doc: d })
  const setPageBlocks = (blocks: HubBlock[]) => setDoc({ ...doc, pages: doc.pages.map((x) => (x.id === p.id ? { ...x, blocks } : x)) })
  const setBlock = (b: HubBlock) => setPageBlocks(p.blocks.map((x) => (x.id === b.id ? b : x)))
  const move = <T,>(arr: T[], i: number, d: number) => { const a = [...arr]; const [x] = a.splice(i, 1); a.splice(i + d, 0, x); return a }
  const link = `${location.origin}/b/${hub.token}`

  return (
    <div className="hub-editor">
      <div className="hub-bar">
        <input className="title-input" value={draft.brand_name} onChange={(e) => setDraft({ ...draft, brand_name: e.target.value })} />
        <div className="segmented">
          <button className={mode === 'edit' ? 'on' : ''} onClick={() => setMode('edit')}><PenLine size={12} />Édition</button>
          <button className={mode === 'desktop' ? 'on' : ''} onClick={() => setMode('desktop')}><Monitor size={12} />Aperçu</button>
          <button className={mode === 'mobile' ? 'on' : ''} onClick={() => setMode('mobile')}><Smartphone size={12} />Mobile</button>
        </div>
        <span className="faint small">{save.state === 'saving' ? 'Enregistrement…' : save.state === 'saved' ? 'Enregistré' : save.state === 'error' ? '' : ''}</span>
        {save.error && <span className="error">{save.error}</span>}
        <span className="grow" />
        <span className={`badge ${hub.status === 'published' ? 'green' : ''}`}>{hub.status === 'published' ? (hub.has_password ? 'Publié · protégé' : 'Publié') : 'Brouillon'}</span>
        {hub.status === 'published' && (
          <button className="btn sm" onClick={() => { navigator.clipboard.writeText(link); setCopied(true); setTimeout(() => setCopied(false), 1500) }}><Copy size={12} />{copied ? 'Lien copié' : 'Copier le lien'}</button>
        )}
        <div style={{ position: 'relative' }}>
          <button className="btn primary sm" onClick={() => setPublishing(!publishing)}><Globe size={12} />{hub.status === 'published' ? 'Partage' : 'Publier'}</button>
          {publishing && (
            <div className="card pop">
              <strong>Publier le Brand Hub</strong>
              <p className="muted small">Il apparaît dans l'espace de {client.name} et devient lisible par lien. Ajoutez un mot de passe pour protéger le lien public.</p>
              <input className="input" type="password" placeholder={hub.has_password ? 'Nouveau mot de passe (vide = lien ouvert)' : 'Mot de passe (facultatif)'} value={password} onChange={(e) => setPassword(e.target.value)} />
              {err && <p className="error">{err}</p>}
              <div className="row-end">
                {hub.status === 'published' && <button className="btn sm ghost" onClick={() => api.unpublishBrandHub(studio.id, client.id).then((h) => { setHub(h); setPublishing(false) })}>Dépublier</button>}
                <button className="btn sm primary" onClick={() => { setErr(null); api.publishBrandHub(studio.id, client.id, password || null).then((h) => { setHub(h); setPublishing(false); setPassword('') }, (e) => setErr(e.message)) }}>{hub.status === 'published' ? 'Mettre à jour' : 'Publier'}</button>
              </div>
            </div>
          )}
        </div>
      </div>

      {mode !== 'edit' ? (
        <div className={`hub-preview ${mode}`}>
          <BrandHubView hub={{ brand_name: draft.brand_name, doc, ai_brief: hub.ai_brief }} mobile={mode === 'mobile'} />
        </div>
      ) : (
        <div className="hub-edit-grid">
          <aside className="hub-pages">
            <div className="panel-label">Pages</div>
            {doc.pages.map((x, i) => (
              <div key={x.id} className={`hub-page-item ${i === page ? 'on' : ''}`} onClick={() => setPage(i)}>
                <span className="faint">{String(i + 1).padStart(2, '0')}</span>
                {i === page
                  ? <input value={x.title} onChange={(e) => setDoc({ ...doc, pages: doc.pages.map((y) => (y.id === x.id ? { ...y, title: e.target.value } : y)) })} />
                  : <span className="t">{x.title}</span>}
                {i === page && (
                  <span className="acts">
                    <button disabled={i === 0} onClick={(e) => { e.stopPropagation(); setDoc({ ...doc, pages: move(doc.pages, i, -1) }); setPage(i - 1) }}><ArrowUp size={11} /></button>
                    <button disabled={i === doc.pages.length - 1} onClick={(e) => { e.stopPropagation(); setDoc({ ...doc, pages: move(doc.pages, i, 1) }); setPage(i + 1) }}><ArrowDown size={11} /></button>
                    <button disabled={doc.pages.length === 1} onClick={(e) => { e.stopPropagation(); if (confirm(`Supprimer la page « ${x.title} » ?`)) { setDoc({ ...doc, pages: doc.pages.filter((y) => y.id !== x.id) }); setPage(0) } }}><Trash2 size={11} /></button>
                  </span>
                )}
              </div>
            ))}
            <button className="btn sm ghost" onClick={() => { setDoc({ ...doc, pages: [...doc.pages, { id: uid(), title: 'Nouvelle page', blocks: [newBlock('heading')] }] }); setPage(doc.pages.length) }}><Plus size={12} />Ajouter une page</button>
          </aside>

          <div className="hub-canvas">
            <div className="hub light-canvas" style={{ fontFamily: `'${doc.styles.fonts.body}', system-ui, sans-serif` }}>
              <div className="hub-page">
                {p.blocks.map((b, i) => (
                  <div key={b.id} className="hub-block-edit">
                    <div className="block-tools">
                      <button disabled={i === 0} onClick={() => setPageBlocks(move(p.blocks, i, -1))} title="Monter"><ArrowUp size={12} /></button>
                      <button disabled={i === p.blocks.length - 1} onClick={() => setPageBlocks(move(p.blocks, i, 1))} title="Descendre"><ArrowDown size={12} /></button>
                      <button onClick={() => setPageBlocks(p.blocks.filter((x) => x.id !== b.id))} title="Supprimer"><Trash2 size={12} /></button>
                    </div>
                    <BlockEditor b={b} onChange={setBlock} doc={doc} brand={draft.brand_name} aiBrief={hub.ai_brief} />
                  </div>
                ))}
                <AddBlock onAdd={(t) => setPageBlocks([...p.blocks, newBlock(t)])} />
              </div>
            </div>
          </div>

          <StylesPanel doc={doc} setDoc={setDoc} />
        </div>
      )}
    </div>
  )
}

function AddBlock({ onAdd }: { onAdd: (t: HubBlock['type']) => void }) {
  const [open, setOpen] = useState(false)
  return (
    <div className="add-block">
      <button className="add-block-btn" onClick={() => setOpen(!open)}><Plus size={13} />Ajouter un bloc</button>
      {open && (
        <div className="add-block-menu">
          {BLOCKS.map((b) => <button key={b.type} onClick={() => { onAdd(b.type); setOpen(false) }}>{b.label}</button>)}
        </div>
      )}
    </div>
  )
}

const lines = (s: string) => s.split('\n').map((x) => x.trim()).filter(Boolean)

/** Champs d'édition pour les blocs à contenu ; les autres s'affichent tels quels. */
function BlockEditor({ b, onChange, doc, brand, aiBrief }: { b: HubBlock; onChange: (b: HubBlock) => void; doc: HubDoc; brand: string; aiBrief: string }) {
  const display = { fontFamily: `'${doc.styles.fonts.display}', serif` }
  switch (b.type) {
    case 'heading': return <textarea className="hub-h edit" style={display} rows={Math.max(1, Math.ceil(b.text.length / 28))} value={b.text} onChange={(e) => onChange({ ...b, text: e.target.value.replace(/\n/g, ' ') })} />
    case 'text': return <AutoText className="hub-p edit" value={b.text} placeholder="Écrivez ici…" onChange={(text) => onChange({ ...b, text })} />
    case 'quote': return (
      <div className="hub-quote" style={display}>
        <AutoText className="edit" value={b.text} placeholder="Une phrase qui résume la marque" onChange={(text) => onChange({ ...b, text })} />
        <input className="edit cite" value={b.author} placeholder="Auteur (facultatif)" onChange={(e) => onChange({ ...b, author: e.target.value })} />
      </div>
    )
    case 'image': return (
      <div>
        {b.url && <HubBlockView b={b} doc={doc} brand={brand} aiBrief={aiBrief} />}
        <div className="edit-fields"><input className="input" placeholder="Adresse de l'image (https://…)" value={b.url} onChange={(e) => onChange({ ...b, url: e.target.value })} /><input className="input" placeholder="Légende" value={b.caption} onChange={(e) => onChange({ ...b, caption: e.target.value })} /></div>
      </div>
    )
    case 'gallery': return (
      <div>
        <HubBlockView b={b} doc={doc} brand={brand} aiBrief={aiBrief} />
        <div className="edit-fields">
          <AutoText className="textarea" value={b.images.map((i) => i.url).join('\n')} placeholder="Une adresse d'image par ligne" onChange={(t) => onChange({ ...b, images: lines(t).map((url) => b.images.find((i) => i.url === url) ?? { url, caption: '' }) })} />
        </div>
      </div>
    )
    case 'keywords': return (
      <div>
        <HubBlockView b={b} doc={doc} brand={brand} aiBrief={aiBrief} />
        <div className="edit-fields"><input className="input" placeholder="Mots-clés séparés par des virgules" value={b.words.join(', ')} onChange={(e) => onChange({ ...b, words: e.target.value.split(',').map((w) => w.trim()).filter(Boolean) })} /></div>
      </div>
    )
    case 'do_dont': return (
      <div className="hub-dodont">
        <div><strong className="ok">À faire</strong><AutoText className="textarea" value={b.dos.join('\n')} placeholder="Une règle par ligne" onChange={(t) => onChange({ ...b, dos: lines(t) })} /></div>
        <div><strong className="no">À éviter</strong><AutoText className="textarea" value={b.donts.join('\n')} placeholder="Une règle par ligne" onChange={(t) => onChange({ ...b, donts: lines(t) })} /></div>
      </div>
    )
    case 'scales': return (
      <div className="hub-scales">
        {b.items.map((s, k) => (
          <div key={k} className="hub-scale edit">
            <input value={s.low} onChange={(e) => onChange({ ...b, items: b.items.map((x, j) => (j === k ? { ...x, low: e.target.value } : x)) })} />
            <input type="range" min={-100} max={100} value={s.value} onChange={(e) => onChange({ ...b, items: b.items.map((x, j) => (j === k ? { ...x, value: +e.target.value } : x)) })} />
            <input value={s.high} onChange={(e) => onChange({ ...b, items: b.items.map((x, j) => (j === k ? { ...x, high: e.target.value } : x)) })} />
            <button className="icon-btn" onClick={() => onChange({ ...b, items: b.items.filter((_, j) => j !== k) })}><X size={12} /></button>
          </div>
        ))}
        <button className="link" onClick={() => onChange({ ...b, items: [...b.items, { low: 'Sobre', high: 'Expressive', value: 0 }] })}>+ Ajouter un curseur</button>
      </div>
    )
    default: return <HubBlockView b={b} doc={doc} brand={brand} aiBrief={aiBrief} />
  }
}

function AutoText({ value, onChange, className, placeholder }: { value: string; onChange: (v: string) => void; className?: string; placeholder?: string }) {
  return (
    <textarea
      className={className}
      value={value}
      placeholder={placeholder}
      rows={Math.max(2, value.split('\n').length + Math.floor(value.length / 90))}
      onChange={(e) => onChange(e.target.value)}
    />
  )
}

function StylesPanel({ doc, setDoc }: { doc: HubDoc; setDoc: (d: HubDoc) => void }) {
  const st = doc.styles
  const set = (s: Partial<HubDoc['styles']>) => setDoc({ ...doc, styles: { ...st, ...s } })
  return (
    <aside className="hub-styles">
      <div className="panel-label">Couleurs</div>
      {st.colors.map((c, i) => (
        <div key={i} className="style-color">
          <input type="color" value={/^#[0-9a-fA-F]{6}$/.test(c.hex) ? c.hex : '#000000'} onChange={(e) => set({ colors: st.colors.map((x, j) => (j === i ? { ...x, hex: e.target.value.toUpperCase() } : x)) })} />
          <input className="name" value={c.name} onChange={(e) => set({ colors: st.colors.map((x, j) => (j === i ? { ...x, name: e.target.value } : x)) })} />
          <input className="hex" value={c.hex} onChange={(e) => set({ colors: st.colors.map((x, j) => (j === i ? { ...x, hex: e.target.value } : x)) })} />
          <button className="icon-btn" onClick={() => set({ colors: st.colors.filter((_, j) => j !== i) })}><X size={12} /></button>
        </div>
      ))}
      <button className="btn sm ghost" onClick={() => set({ colors: [...st.colors, { name: 'Nouvelle', hex: '#888888' }] })}><Plus size={12} />Couleur</button>

      <div className="panel-label">Typographies</div>
      <datalist id="gfonts">{FONTS.map((f) => <option key={f} value={f} />)}</datalist>
      <label className="field"><span className="faint small">Titres</span><input className="input" list="gfonts" value={st.fonts.display} onChange={(e) => set({ fonts: { ...st.fonts, display: e.target.value } })} /></label>
      <label className="field"><span className="faint small">Textes</span><input className="input" list="gfonts" value={st.fonts.body} onChange={(e) => set({ fonts: { ...st.fonts, body: e.target.value } })} /></label>

      <div className="panel-label">Logos</div>
      {st.logos.map((l, i) => (
        <div key={i} className="style-logo">
          <input className="input" placeholder="Nom" value={l.name} onChange={(e) => set({ logos: st.logos.map((x, j) => (j === i ? { ...x, name: e.target.value } : x)) })} />
          <input className="input" placeholder="https://… (PNG ou SVG)" value={l.url} onChange={(e) => set({ logos: st.logos.map((x, j) => (j === i ? { ...x, url: e.target.value } : x)) })} />
          <div className="row" style={{ alignItems: 'center', gap: 6 }}>
            <input type="color" value={l.background} onChange={(e) => set({ logos: st.logos.map((x, j) => (j === i ? { ...x, background: e.target.value.toUpperCase() } : x)) })} style={{ flex: 'none' }} />
            <span className="faint small">Fond conseillé</span>
            <button className="icon-btn" style={{ flex: 'none' }} onClick={() => set({ logos: st.logos.filter((_, j) => j !== i) })}><Trash2 size={12} /></button>
          </div>
        </div>
      ))}
      <button className="btn sm ghost" onClick={() => set({ logos: [...st.logos, { name: 'Logo principal', url: '', background: st.colors[0]?.hex ?? '#FFFFFF' }] })}><Plus size={12} />Logo</button>
      <p className="faint small" style={{ marginTop: 12 }}><Eye size={11} /> Le client voit ce Brand Hub dans son espace dès qu'il est publié.</p>
    </aside>
  )
}
