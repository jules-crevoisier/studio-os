import { Check, Copy, Download, FileText, Lock } from 'lucide-react'
import { useEffect, useState, type ReactNode } from 'react'
import { api, type BrandHub, type HubBlock, type HubDoc } from '../api'
import { useGoogleFonts } from './BoardView'

const slug = (s: string) => s.toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g, '').replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '')

function download(name: string, content: string, type: string) {
  const url = URL.createObjectURL(new Blob([content], { type }))
  const a = document.createElement('a')
  a.href = url
  a.download = name
  a.click()
  setTimeout(() => URL.revokeObjectURL(url), 1000)
}

export function cssTokens(brand: string, doc: HubDoc) {
  const lines = doc.styles.colors.map((c) => `  --${slug(brand)}-${slug(c.name) || 'couleur'}: ${c.hex};`)
  lines.push(`  --${slug(brand)}-font-display: '${doc.styles.fonts.display}';`, `  --${slug(brand)}-font-body: '${doc.styles.fonts.body}';`)
  return `/* ${brand} : couleurs et typographies */\n:root {\n${lines.join('\n')}\n}\n`
}

function contrast(hex: string) {
  const n = parseInt(hex.slice(1), 16)
  return 0.299 * ((n >> 16) & 255) + 0.587 * ((n >> 8) & 255) + 0.114 * (n & 255) > 150 ? '#111' : '#fff'
}

/** Rendu d'un bloc. `edit` permet à l'éditeur de remplacer certains blocs par leurs champs. */
export function HubBlockView({ b, doc, brand, aiBrief }: { b: HubBlock; doc: HubDoc; brand: string; aiBrief: string }) {
  const [copied, setCopied] = useState<string | null>(null)
  const copy = (hex: string) => { navigator.clipboard.writeText(hex); setCopied(hex); setTimeout(() => setCopied(null), 1200) }
  const display = { fontFamily: `'${doc.styles.fonts.display}', serif` }
  switch (b.type) {
    case 'heading': return <h2 className="hub-h" style={display}>{b.text}</h2>
    case 'text': return <p className="hub-p">{b.text}</p>
    case 'quote': return <blockquote className="hub-quote" style={display}>{b.text}{b.author && <cite>{b.author}</cite>}</blockquote>
    case 'divider': return <hr className="hub-hr" />
    case 'image': return b.url ? <figure className="hub-figure"><img src={b.url} alt={b.caption} />{b.caption && <figcaption>{b.caption}</figcaption>}</figure> : null
    case 'gallery': return (
      <div className="hub-gallery">
        {b.images.map((i, k) => <figure key={k}><img src={i.url} alt={i.caption} loading="lazy" />{i.credit && <figcaption>{i.credit}</figcaption>}</figure>)}
      </div>
    )
    case 'keywords': return <div className="hub-keywords">{b.words.map((w) => <span key={w}>{w}</span>)}</div>
    case 'scales': return (
      <div className="hub-scales">
        {b.items.map((s, k) => (
          <div key={k} className="hub-scale"><span>{s.low}</span><div><i style={{ left: `${(s.value + 100) / 2}%` }} /></div><span>{s.high}</span></div>
        ))}
      </div>
    )
    case 'do_dont': return (
      <div className="hub-dodont">
        <div><strong className="ok">À faire</strong>{b.dos.map((d, k) => <p key={k}><Check size={13} />{d}</p>)}</div>
        <div><strong className="no">À éviter</strong>{b.donts.map((d, k) => <p key={k}>✕ {d}</p>)}</div>
      </div>
    )
    case 'palette': return (
      <div className="hub-palette">
        {doc.styles.colors.map((c) => (
          <button key={c.hex + c.name} className="hub-color" onClick={() => copy(c.hex)} title="Copier le code">
            <span className="chip" style={{ background: c.hex, color: contrast(c.hex) }}>{copied === c.hex ? 'Copié' : <Copy size={14} />}</span>
            <strong>{c.name}</strong><small>{c.hex}</small>
          </button>
        ))}
      </div>
    )
    case 'type': return (
      <div className="hub-type">
        <div><small>Titres</small><div className="aa" style={display}>Aa</div><strong style={display}>{doc.styles.fonts.display}</strong><p style={display}>ABCDEFGHIJKLMNOPQRSTUVWXYZ<br />abcdefghijklmnopqrstuvwxyz 0123456789</p></div>
        <div><small>Textes</small><div className="aa" style={{ fontFamily: `'${doc.styles.fonts.body}', sans-serif` }}>Aa</div><strong style={{ fontFamily: `'${doc.styles.fonts.body}', sans-serif` }}>{doc.styles.fonts.body}</strong><p style={{ fontFamily: `'${doc.styles.fonts.body}', sans-serif` }}>Une marque se reconnaît à sa voix autant qu'à son logo. Ce texte montre la police de lecture.</p></div>
      </div>
    )
    case 'logos': return doc.styles.logos.length ? (
      <div className="hub-logos">
        {doc.styles.logos.map((l, k) => <figure key={k} style={{ background: l.background }}><img src={l.url} alt={l.name} /><figcaption style={{ color: contrast(l.background) }}>{l.name}</figcaption></figure>)}
      </div>
    ) : <p className="hub-empty">Les logos apparaîtront ici.</p>
    case 'downloads': return (
      <div className="hub-downloads">
        <button onClick={() => download(`${slug(brand)}-couleurs.css`, cssTokens(brand, doc), 'text/css')}><Download size={15} /><span><strong>Couleurs et polices</strong><small>Variables CSS</small></span></button>
        <button onClick={() => download(`${slug(brand)}-couleurs.json`, JSON.stringify(doc.styles.colors, null, 2), 'application/json')}><Download size={15} /><span><strong>Palette</strong><small>JSON</small></span></button>
        <button onClick={() => download(`${slug(brand)}-pour-ia.md`, aiBrief, 'text/markdown')}><FileText size={15} /><span><strong>Fiche pour les IA</strong><small>Markdown, à donner à ChatGPT ou Claude</small></span></button>
        {doc.styles.logos.map((l, k) => (
          <a key={k} href={l.url} target="_blank" rel="noreferrer" download><Download size={15} /><span><strong>{l.name}</strong><small>Logo</small></span></a>
        ))}
      </div>
    )
  }
}

/** Brand Hub tel que le client le voit : navigation à gauche, page au centre, en clair. */
export function BrandHubView({ hub, header, mobile }: { hub: Pick<BrandHub, 'brand_name' | 'doc' | 'ai_brief'>; header?: ReactNode; mobile?: boolean }) {
  const [page, setPage] = useState(0)
  useGoogleFonts([hub.doc.styles.fonts.display, hub.doc.styles.fonts.body])
  const p = hub.doc.pages[Math.min(page, hub.doc.pages.length - 1)]
  return (
    <div className={`hub ${mobile ? 'mobile' : ''}`} style={{ fontFamily: `'${hub.doc.styles.fonts.body}', system-ui, sans-serif` }}>
      <nav className="hub-nav">
        <div className="hub-brand" style={{ fontFamily: `'${hub.doc.styles.fonts.display}', serif` }}>{hub.brand_name}</div>
        {hub.doc.pages.map((x, i) => (
          <button key={x.id} className={i === page ? 'on' : ''} onClick={() => setPage(i)}><span>{String(i + 1).padStart(2, '0')}</span>{x.title}</button>
        ))}
        <div className="grow" />
        <button className="hub-dl" onClick={() => download(`${slug(hub.brand_name)}-pour-ia.md`, hub.ai_brief, 'text/markdown')}><FileText size={13} />Fiche pour les IA</button>
      </nav>
      <main className="hub-main">
        {header}
        <div className="hub-page">
          {p.blocks.map((b) => <HubBlockView key={b.id} b={b} doc={hub.doc} brand={hub.brand_name} aiBrief={hub.ai_brief} />)}
          {page < hub.doc.pages.length - 1 && (
            <button className="hub-next" onClick={() => { setPage(page + 1); window.scrollTo(0, 0) }}>
              <small>Page suivante</small>{hub.doc.pages[page + 1].title} →
            </button>
          )}
        </div>
      </main>
    </div>
  )
}

/** Lien public /b/<token>, avec mot de passe éventuel. */
export function PublicBrandHub({ token }: { token: string }) {
  const [hub, setHub] = useState<BrandHub | null>(null)
  const [needsPassword, setNeedsPassword] = useState(false)
  const [password, setPassword] = useState('')
  const [err, setErr] = useState<string | null>(null)
  const load = (pw?: string) => api.publicBrandHub(token, pw).then((h) => { setHub(h); setNeedsPassword(false) }, (e) => {
    if (e.message.includes('mot de passe')) { setNeedsPassword(true); if (pw) setErr('Mot de passe incorrect.') } else setErr('Ce lien est invalide ou n’est plus publié.')
  })
  // eslint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => { load() }, [token])
  if (hub) return <BrandHubView hub={hub} />
  if (needsPassword) return (
    <div className="center">
      <form className="auth" onSubmit={(e) => { e.preventDefault(); setErr(null); load(password) }}>
        <div className="mark-lg"><Lock size={16} /></div>
        <h1>Brand Hub protégé</h1>
        <p className="muted small">Saisissez le mot de passe transmis par le studio.</p>
        <input className="input" type="password" autoFocus value={password} onChange={(e) => setPassword(e.target.value)} />
        <button className="btn primary block" disabled={!password}>Ouvrir</button>
        {err && <p className="error">{err}</p>}
      </form>
    </div>
  )
  return <div className="center"><p className={err ? 'error' : 'muted'}>{err ?? 'Chargement…'}</p></div>
}
