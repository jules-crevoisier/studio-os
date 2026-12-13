export type StepStatus = 'locked' | 'ready' | 'in_progress' | 'done' | 'skipped'

export interface Studio { id: string; name: string; slug: string }
export interface Me {
  kind: 'member' | 'client'
  id: string
  name: string
  email: string
  studio: Studio
}
export interface Client {
  id: string
  name: string
  company: string | null
  email: string
  locale: string
  color: string
  billing_address: string | null
}
export interface Phase { name: string; total: number; done: number }
export interface ProjectSummary {
  id: string
  client_id: string
  client_name: string
  client_color: string
  name: string
  phases: Phase[]
  current_phase: string | null
  start_date: string | null
  end_date: string | null
}
export interface Step {
  key: string
  title: string
  stage: string
  kind: string
  audience: 'client' | 'studio'
  status: StepStatus
  finished_at: string | null
}
export interface ProjectDetail {
  id: string
  name: string
  client: Client
  stages: string[]
  steps: Step[]
}
export type StepTrigger = { type: 'manual' } | { type: 'after'; steps: string[] } | { type: 'delay'; steps: string[]; days: number }
export interface TemplateStep {
  key: string
  title: string
  stage: string
  kind: string
  audience: 'client' | 'studio'
  trigger: StepTrigger
  form?: string
}
export interface ProcessDefinition { name: string; stages: string[]; steps: TemplateStep[] }
export interface ProcessTemplate extends ProcessDefinition { id: string; builtin: boolean; is_default: boolean; projects: number }
export interface FormTemplate { id: string; title: string; intro: string; sections: { title: string; questions: unknown[] }[] }
export interface ProjectForm {
  step_key: string
  form_id: string
  token: string
  submitted_at: string | null
  profile: { scores: { key: string; low: string; high: string; value: number }[]; keywords: string[] } | null
}

export interface ContractSection { title: string; body: string }
export interface Contract {
  id: string
  client_id: string
  project_id: string | null
  title: string
  effective_date: string | null
  sections: ContractSection[]
  status: 'draft' | 'sent' | 'signed' | 'void'
  version: number
  token: string
  studio_signer: string | null
  studio_signed_at: string | null
  client_signer: string | null
  client_signed_at: string | null
  updated_at: string
}
export interface InvoiceLine { description: string; unit_price: number; quantity: number }
export interface Invoice {
  id: string
  client_id: string
  project_id: string | null
  number: string | null
  issue_date: string
  due_date: string
  currency: string
  lines: InvoiceLine[]
  vat_rate: number
  notes: string
  payment_link: string | null
  status: 'draft' | 'sent' | 'paid' | 'void'
  token: string
  totals: { subtotal: number; vat: number; total: number }
  overdue: boolean
  paid: number
}
export interface StudioSettings {
  name: string
  legal_name: string | null
  address: string | null
  siret: string | null
  vat_number: string | null
  iban: string | null
  bic: string | null
}

export interface RoomReview { step_key: string; decision: 'approved' | 'changes'; comment: string; author_name: string; created_at: string }
export type RoomAction =
  | { type: 'form'; token: string }
  | { type: 'contract'; token: string }
  | { type: 'invoice'; token: string }
  | { type: 'review' }
  | { type: 'board'; id: string }
  | { type: 'waiting' }
export interface RoomStep extends Step { action: RoomAction | null; last_review: RoomReview | null }
export interface RoomPhase { name: string; state: 'done' | 'current' | 'upcoming'; total: number; done: number }
export interface RoomProject { id: string; name: string; start_date: string | null; end_date: string | null; phases: RoomPhase[]; steps: RoomStep[] }
export interface Room {
  studio: { name: string; slug: string }
  client: { id: string; name: string; color: string }
  welcome: { title: string; body: string; show: boolean }
  projects: RoomProject[]
  contracts: { id: string; title: string; status: Contract['status']; version: number; token: string; client_signed_at: string | null }[]
  boards: BoardSummary[]
  brand_hub: boolean
  events: CalEvent[]
  invoices: { id: string; number: string | null; due_date: string; total: number; currency: string; status: Invoice['status']; token: string; paid: number }[]
}
export interface Swatch { hex: string; name: string }
export interface Direction { key: string; name: string; summary: string; palette: Swatch[]; fonts: { display: string; body: string } | null; fit: number | null }
export interface BoardItem {
  id: string; direction: string | null; url: string; thumb: string | null; width: number | null; height: number | null
  caption: string; credit: string | null; source_url: string | null; client_vote: 'like' | 'dislike' | null; client_comment: string | null
}
export interface Board {
  id: string; client_id: string | null; project_id: string | null; title: string; status: 'draft' | 'shared'
  chosen_direction: string | null; chosen_comment: string | null; chosen_at: string | null
  directions: Direction[]; items: BoardItem[]
}
export interface BoardSummary {
  id: string; client_id: string | null; project_id: string | null; title: string; status: 'draft' | 'shared'
  chosen_direction: string | null; updated_at: string; images: number; covers: string[]
}
export type HubBlock = { id: string } & (
  | { type: 'heading'; text: string }
  | { type: 'text'; text: string }
  | { type: 'image'; url: string; caption: string }
  | { type: 'gallery'; images: { url: string; caption: string; credit?: string | null }[] }
  | { type: 'palette' } | { type: 'type' } | { type: 'logos' } | { type: 'downloads' } | { type: 'divider' }
  | { type: 'keywords'; words: string[] }
  | { type: 'scales'; items: { low: string; high: string; value: number }[] }
  | { type: 'do_dont'; dos: string[]; donts: string[] }
  | { type: 'quote'; text: string; author: string }
)
export interface HubDoc {
  styles: { colors: { name: string; hex: string }[]; fonts: { display: string; body: string }; logos: { name: string; url: string; background: string }[] }
  pages: { id: string; title: string; blocks: HubBlock[] }[]
}
export interface BrandHub {
  brand_name: string; doc: HubDoc; status: 'draft' | 'published'; token: string; has_password: boolean
  published_at: string | null; updated_at: string; ai_brief: string
}
export interface Member { id: string; name: string; email: string; role: string }
export type TaskStatus = 'todo' | 'doing' | 'done'
export interface Task {
  id: string; client_id: string | null; project_id: string | null; parent_id: string | null; title: string; notes: string
  status: TaskStatus; due_date: string | null; assignee_id: string | null; position: number; done_at: string | null; created_at: string
}
export interface ProcessTask { project_id: string; project_name: string; client_id: string; step_key: string; title: string; stage: string; status: StepStatus }
export type TaskInput = Pick<Task, 'title' | 'notes' | 'status' | 'due_date' | 'client_id' | 'project_id' | 'parent_id' | 'assignee_id'> & { position?: number }
export interface CalEvent {
  id: string; client_id: string | null; project_id: string | null; title: string; kind: 'call' | 'deadline' | 'milestone' | 'other'
  starts_at: string; ends_at: string; all_day: boolean; location: string | null; notes: string
}
export type EventInput = Omit<CalEvent, 'id'>
export interface Marker { kind: 'task' | 'invoice' | 'project_end'; title: string; date: string; client_id: string | null; target: string }
export interface Message { id: string; author_kind: 'member' | 'client'; author_name: string; body: string; created_at: string }

export type OpenState = 'overdue' | 'partial' | 'sent'
export type Bucket = 'a_venir' | '1_30' | '31_60' | '61_90' | '90_plus'
export interface OpenInvoice {
  id: string; client_id: string; number: string | null; issue_date: string; due_date: string; currency: string
  total: number; paid: number; remaining: number; state: OpenState; bucket: Bucket; last_reminder: string | null; reminders: number
}
export interface FinanceOverview {
  year: number; currency: string; received: number; received_last_year_to_date: number; received_last_year: number
  open_total: number; overdue_total: number
  months: { month: number; received: number; last_year: number }[]
  open: OpenInvoice[]; aging: Record<Bucket, number>
  clients: { client_id: string; paid: number; open: number; overdue: number }[]
  reminders_enabled: boolean
}
export interface Payment { id: string; amount: number; paid_on: string; note: string }
export interface Payments { total: number; paid: number; status: Invoice['status']; payments: Payment[] }
export interface StripeConfig { enabled: boolean; key_hint: string | null; test_mode: boolean; webhook_configured: boolean; webhook_url: string }
export interface Artifact {
  id: string; client_id: string | null; title: string; kind: 'html' | 'bundle' | 'link'; url: string | null; entry: string | null
  files: number; size: number; shared: boolean; created_at: string; updated_at: string; view_url: string; figma: boolean
}
export type CanvasItemType = 'note' | 'text' | 'frame' | 'image' | 'link' | 'artifact' | 'arrow'
export interface CanvasItem {
  id: string; type: CanvasItemType; x: number; y: number; w: number; h: number
  text?: string; color?: string; src?: string; url?: string; artifact_id?: string; from?: string; to?: string
}
export interface CanvasComment { id: string; x: number; y: number; author_kind: 'member' | 'client'; author_name: string; body: string; resolved: boolean; created_at: string }
export interface CanvasSummary { id: string; client_id: string | null; title: string; shared: boolean; items: number; updated_at: string }
export interface CanvasFull {
  id: string; client_id: string | null; title: string; doc: { items: CanvasItem[] }; version: number; shared: boolean; updated_at: string
  comments: CanvasComment[]; artifacts: Record<string, { title: string; kind: string; view_url: string }>
}
export interface ReminderSettings { enabled: boolean; texts: { before: string; due: string; after: string } }
export type Cycle = 'monthly' | 'quarterly' | 'yearly'
export interface SubscriptionInput { name: string; amount: number; currency: string; cycle: Cycle; anchor_date: string; category: string; url: string | null; active: boolean }
export interface Subscription extends SubscriptionInput { id: string; next_payment: string; monthly: number }
export interface Subscriptions { subscriptions: Subscription[]; monthly_total: number; yearly_total: number; by_category: Record<string, number>; renewals: { id: string; date: string }[] }

export interface LibFile {
  id: string; client_id: string | null; folder_id: string | null; name: string; mime: string; size: number; shared: boolean
  uploaded_by: 'studio' | 'client'; uploader_name: string; created_at: string; family: 'image' | 'video' | 'pdf' | 'font' | 'archive' | 'file'; url: string
}
export interface LibFolder { id: string; client_id: string | null; parent_id: string | null; name: string; created_at: string }
export interface Library { folders: LibFolder[]; files: LibFile[] }
export type DocKind = 'page' | 'link' | 'file'
export interface DocSummary { id: string; client_id: string | null; project_id: string | null; title: string; kind: DocKind; updated_at: string; version: number | null; needs_review: boolean | null; decision: 'approved' | 'changes' | null; comments: number }
export interface DocVersion { id: string; number: number; body: string; url: string | null; file_id: string | null; note: string; needs_review: boolean; decision: 'approved' | 'changes' | null; decided_at: string | null; decided_by: string | null; created_at: string; file: LibFile | null; figma: boolean }
export interface DocComment { id: string; version: number | null; author_kind: 'studio' | 'client'; author_name: string; body: string; created_at: string }
export interface Doc { id: string; client_id: string | null; project_id: string | null; title: string; kind: DocKind; draft_body: string; draft_url: string | null; draft_file: string | null; created_at: string; updated_at: string; draft_file_info: LibFile | null; versions: DocVersion[]; comments: DocComment[] }
export interface DocDraft { title: string; draft_body: string; draft_url: string | null; draft_file: string | null }

async function call<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(path, {
    ...init,
    headers: { 'content-type': 'application/json', ...init?.headers },
  })
  const body = await res.json().catch(() => ({}))
  if (!res.ok) throw new Error(body.error ?? `Erreur ${res.status}`)
  return body as T
}

export async function upload<T>(path: string, file: File): Promise<T> {
  const res = await fetch(path, { method: 'POST', body: file, headers: { 'content-type': 'application/octet-stream' } })
  const body = await res.json().catch(() => ({}))
  if (!res.ok) throw new Error(body.error ?? (res.status === 413 ? 'Fichier trop lourd (50 Mo au plus)' : `Erreur ${res.status}`))
  return body as T
}

const post = <T,>(path: string, data: unknown) =>
  call<T>(path, { method: 'POST', body: JSON.stringify(data) })

export const api = {
  me: () => call<Me>('/api/auth/me'),
  signup: (d: { studio_name: string; slug: string; name: string; email: string }) => post('/api/auth/signup', d),
  requestCode: (email: string) => post('/api/auth/request-code', { email, kind: 'member' }),
  verify: (email: string, code: string) => post<Me>('/api/auth/verify', { email, code, kind: 'member' }),
  logout: () => post('/api/auth/logout', {}),
  templates: (s: string) => call<ProcessTemplate[]>(`/api/studios/${s}/templates`),
  createTemplate: (s: string, from?: string) => post<ProcessTemplate>(`/api/studios/${s}/templates`, { from }),
  saveTemplate: (s: string, id: string, v: ProcessDefinition) => call<ProcessTemplate>(`/api/studios/${s}/templates/${id}`, { method: 'PUT', body: JSON.stringify(v) }),
  deleteTemplate: (s: string, id: string) => call<ProcessTemplate[]>(`/api/studios/${s}/templates/${id}`, { method: 'DELETE' }),
  defaultTemplate: (s: string, id: string) => post<ProcessTemplate[]>(`/api/studios/${s}/templates/${id}/default`, {}),
  formTemplates: () => call<FormTemplate[]>('/api/form-templates'),
  clients: (s: string) => call<Client[]>(`/api/studios/${s}/clients`),
  createClient: (s: string, c: { name: string; company?: string; email: string; color: string }) =>
    post<Client>(`/api/studios/${s}/clients`, c),
  projects: (s: string) => call<ProjectSummary[]>(`/api/studios/${s}/projects`),
  createProject: (
    s: string,
    p: { client_id: string; name: string; template: string; start_date?: string; end_date?: string },
  ) => post<ProjectDetail>(`/api/studios/${s}/projects`, p),
  project: (s: string, p: string) => call<ProjectDetail>(`/api/studios/${s}/projects/${p}`),
  forms: (s: string, p: string) => call<ProjectForm[]>(`/api/studios/${s}/projects/${p}/forms`),
  settings: (s: string) => call<StudioSettings>(`/api/studios/${s}/settings`),
  stripe: (s: string) => call<StripeConfig>(`/api/studios/${s}/stripe`),
  saveStripe: (s: string, v: { secret_key?: string; webhook_secret?: string }) => call<StripeConfig>(`/api/studios/${s}/stripe`, { method: 'PUT', body: JSON.stringify(v) }),
  disableStripe: (s: string) => call<StripeConfig>(`/api/studios/${s}/stripe`, { method: 'DELETE' }),
  saveSettings: (s: string, v: StudioSettings) => call<StudioSettings>(`/api/studios/${s}/settings`, { method: 'PUT', body: JSON.stringify(v) }),
  contracts: (s: string, c: string) => call<Contract[]>(`/api/studios/${s}/clients/${c}/contracts`),
  createContract: (s: string, c: string, project_id?: string) => post<Contract>(`/api/studios/${s}/clients/${c}/contracts`, { project_id }),
  contract: (s: string, id: string) => call<Contract>(`/api/studios/${s}/contracts/${id}`),
  saveContract: (s: string, id: string, v: Pick<Contract, 'title' | 'effective_date' | 'sections'>) =>
    call<Contract>(`/api/studios/${s}/contracts/${id}`, { method: 'PUT', body: JSON.stringify(v) }),
  publishContract: (s: string, id: string, name: string) => post<Contract>(`/api/studios/${s}/contracts/${id}/publish`, { name }),
  reissueContract: (s: string, id: string) => post<Contract>(`/api/studios/${s}/contracts/${id}/reissue`, {}),
  invoices: (s: string, c: string) => call<Invoice[]>(`/api/studios/${s}/clients/${c}/invoices`),
  allInvoices: (s: string) => call<Invoice[]>(`/api/studios/${s}/invoices`),
  createInvoice: (s: string, c: string, project_id?: string) => post<Invoice>(`/api/studios/${s}/clients/${c}/invoices`, { project_id }),
  invoice: (s: string, id: string) => call<Invoice>(`/api/studios/${s}/invoices/${id}`),
  saveInvoice: (s: string, id: string, v: Pick<Invoice, 'issue_date' | 'due_date' | 'lines' | 'vat_rate' | 'notes' | 'payment_link'>) =>
    call<Invoice>(`/api/studios/${s}/invoices/${id}`, { method: 'PUT', body: JSON.stringify(v) }),
  publishInvoice: (s: string, id: string) => post<Invoice>(`/api/studios/${s}/invoices/${id}/publish`, {}),
  finance: (s: string, year?: number) => call<FinanceOverview>(`/api/studios/${s}/finance${year ? `?year=${year}` : ''}`),
  payments: (s: string, id: string) => call<Payments>(`/api/studios/${s}/invoices/${id}/payments`),
  addPayment: (s: string, id: string, v: { amount?: number; paid_on?: string; note?: string }) => post<Payments>(`/api/studios/${s}/invoices/${id}/payments`, v),
  deletePayment: (s: string, id: string, pid: string) => call<Payments>(`/api/studios/${s}/invoices/${id}/payments/${pid}`, { method: 'DELETE' }),
  remind: (s: string, id: string) => post<{ sent_to: string; sent_at: string }>(`/api/studios/${s}/invoices/${id}/remind`, {}),
  reminderSettings: (s: string) => call<ReminderSettings>(`/api/studios/${s}/finance/reminders`),
  saveReminderSettings: (s: string, v: ReminderSettings) => call<ReminderSettings>(`/api/studios/${s}/finance/reminders`, { method: 'PUT', body: JSON.stringify(v) }),
  subscriptions: (s: string, month?: string) => call<Subscriptions>(`/api/studios/${s}/subscriptions${month ? `?month=${month}` : ''}`),
  createSubscription: (s: string, v: SubscriptionInput) => post<Subscription>(`/api/studios/${s}/subscriptions`, v),
  updateSubscription: (s: string, id: string, v: SubscriptionInput) => call<Subscription>(`/api/studios/${s}/subscriptions/${id}`, { method: 'PUT', body: JSON.stringify(v) }),
  deleteSubscription: (s: string, id: string) => call<{ ok: boolean }>(`/api/studios/${s}/subscriptions/${id}`, { method: 'DELETE' }),
  library: (s: string, client?: string) => call<Library>(`/api/studios/${s}/library${client ? `?client=${client}` : ''}`),
  createFolder: (s: string, v: { client_id?: string | null; parent_id?: string | null; name: string }) => post<LibFolder>(`/api/studios/${s}/library/folders`, v),
  renameFolder: (s: string, id: string, name: string) => call<LibFolder>(`/api/studios/${s}/library/folders/${id}`, { method: 'PUT', body: JSON.stringify({ name }) }),
  deleteFolder: (s: string, id: string) => call(`/api/studios/${s}/library/folders/${id}`, { method: 'DELETE' }),
  uploadFile: (s: string, file: File, o: { client?: string; folder?: string | null; shared?: boolean }) =>
    upload<LibFile>(`/api/studios/${s}/library/files?${new URLSearchParams(Object.entries({ name: file.name, client: o.client, folder: o.folder, shared: o.shared ? 'true' : undefined }).filter(([, v]) => v != null && v !== '') as [string, string][]).toString()}`, file),
  updateFile: (s: string, id: string, v: { name: string; folder_id: string | null; client_id: string | null; shared: boolean }) => call<LibFile>(`/api/studios/${s}/library/files/${id}`, { method: 'PUT', body: JSON.stringify(v) }),
  duplicateFile: (s: string, id: string, client_id: string | null) => post<LibFile>(`/api/studios/${s}/library/files/${id}/duplicate`, { client_id }),
  deleteFile: (s: string, id: string) => call(`/api/studios/${s}/library/files/${id}`, { method: 'DELETE' }),
  roomLibrary: () => call<Library>('/api/room/library'),
  artifacts: (s: string, client?: string, all?: boolean) => call<Artifact[]>(`/api/studios/${s}/artifacts?${new URLSearchParams(Object.entries({ client, all: all ? 'true' : undefined }).filter(([, v]) => v) as [string, string][])}`),
  artifact: (s: string, id: string) => call<Artifact>(`/api/studios/${s}/artifacts/${id}`),
  uploadArtifact: (s: string, file: File, client?: string) => upload<Artifact>(`/api/studios/${s}/artifacts?${new URLSearchParams(Object.entries({ name: file.name, client }).filter(([, v]) => v) as [string, string][])}`, file),
  replaceArtifact: (s: string, id: string, file: File) => upload<Artifact>(`/api/studios/${s}/artifacts/${id}/content?name=${encodeURIComponent(file.name)}`, file),
  createArtifactLink: (s: string, v: { title: string; url: string; client_id?: string }) => post<Artifact>(`/api/studios/${s}/artifacts/link`, v),
  updateArtifact: (s: string, id: string, v: { title?: string; shared?: boolean; client_id?: string | null; url?: string; new_link?: boolean }) => call<Artifact>(`/api/studios/${s}/artifacts/${id}`, { method: 'PUT', body: JSON.stringify(v) }),
  deleteArtifact: (s: string, id: string) => call<void>(`/api/studios/${s}/artifacts/${id}`, { method: 'DELETE' }),
  roomArtifacts: () => call<Artifact[]>('/api/room/artifacts'),
  canvases: (s: string, client?: string, all?: boolean) => call<CanvasSummary[]>(`/api/studios/${s}/canvases?${new URLSearchParams(Object.entries({ client, all: all ? 'true' : undefined }).filter(([, v]) => v) as [string, string][])}`),
  canvas: (s: string, id: string) => call<CanvasFull>(`/api/studios/${s}/canvases/${id}`),
  createCanvas: (s: string, v: { title: string; client_id?: string }) => post<CanvasFull>(`/api/studios/${s}/canvases`, v),
  updateCanvas: (s: string, id: string, v: { title?: string; shared?: boolean; client_id?: string | null }) => call<CanvasFull>(`/api/studios/${s}/canvases/${id}`, { method: 'PUT', body: JSON.stringify(v) }),
  deleteCanvas: (s: string, id: string) => call<void>(`/api/studios/${s}/canvases/${id}`, { method: 'DELETE' }),
  saveCanvasDoc: (s: string, id: string, doc: { items: CanvasItem[] }, version: number) => call<{ version: number; updated_at: string }>(`/api/studios/${s}/canvases/${id}/doc`, { method: 'PUT', body: JSON.stringify({ doc, version }) }),
  importBoard: (s: string, id: string, board_id: string, version: number) => post<CanvasFull>(`/api/studios/${s}/canvases/${id}/import-board`, { board_id, version }),
  canvasComment: (s: string, id: string, v: { x: number; y: number; body: string }) => post<CanvasComment>(`/api/studios/${s}/canvases/${id}/comments`, v),
  resolveCanvasComment: (s: string, id: string, cid: string, resolved: boolean) => call<void>(`/api/studios/${s}/canvases/${id}/comments/${cid}`, { method: 'PUT', body: JSON.stringify({ resolved }) }),
  roomCanvases: () => call<CanvasSummary[]>('/api/room/canvases'),
  roomCanvas: (id: string) => call<CanvasFull>(`/api/room/canvases/${id}`),
  roomCanvasComment: (id: string, v: { x: number; y: number; body: string }) => post<CanvasComment>(`/api/room/canvases/${id}/comments`, v),
  roomUpload: (file: File) => upload<LibFile>(`/api/room/library/files?name=${encodeURIComponent(file.name)}`, file),
  documents: (s: string, client?: string) => call<DocSummary[]>(`/api/studios/${s}/documents${client ? `?client=${client}` : ''}`),
  createDocument: (s: string, v: { client_id?: string | null; project_id?: string | null; title: string; kind: DocKind }) => post<Doc>(`/api/studios/${s}/documents`, v),
  document: (s: string, id: string) => call<Doc>(`/api/studios/${s}/documents/${id}`),
  saveDocument: (s: string, id: string, v: DocDraft) => call<Doc>(`/api/studios/${s}/documents/${id}`, { method: 'PUT', body: JSON.stringify(v) }),
  publishDocument: (s: string, id: string, v: { note: string; needs_review: boolean }) => post<Doc>(`/api/studios/${s}/documents/${id}/publish`, v),
  moveDocument: (s: string, id: string, client_id: string | null) => post<Doc>(`/api/studios/${s}/documents/${id}/move`, { client_id }),
  deleteDocument: (s: string, id: string) => call(`/api/studios/${s}/documents/${id}`, { method: 'DELETE' }),
  commentDocument: (s: string, id: string, body: string) => post<Doc>(`/api/studios/${s}/documents/${id}/comments`, { body }),
  roomDocuments: () => call<DocSummary[]>('/api/room/documents'),
  roomDocument: (id: string) => call<Doc>(`/api/room/documents/${id}`),
  roomReviewDocument: (id: string, decision: 'approved' | 'changes', comment: string) => post<Doc>(`/api/room/documents/${id}/review`, { decision, comment }),
  roomCommentDocument: (id: string, body: string) => post<Doc>(`/api/room/documents/${id}/comments`, { body }),
  markPaid: (s: string, id: string) => post<Invoice>(`/api/studios/${s}/invoices/${id}/paid`, {}),
  // Espace client
  publicStudio: (slug: string) => call<{ name: string; slug: string }>(`/api/public/studios/${slug}`),
  clientRequestCode: (email: string, studio_slug: string) => post('/api/auth/request-code', { email, kind: 'client', studio_slug }),
  clientVerify: (email: string, code: string, studio_slug: string) => post<Me>('/api/auth/verify', { email, code, kind: 'client', studio_slug }),
  room: () => call<Room>('/api/room'),
  previewRoom: (s: string, c: string) => call<Room>(`/api/studios/${s}/clients/${c}/room`),
  dismissWelcome: () => post('/api/room/welcome', {}),
  review: (project: string, key: string, decision: 'approved' | 'changes', comment: string) =>
    post<Room>(`/api/room/projects/${project}/steps/${key}/review`, { decision, comment }),
  roomMessages: () => call<Message[]>('/api/room/messages'),
  sendRoomMessage: (body: string) => post<Message[]>('/api/room/messages', { body }),
  clientMessages: (s: string, c: string) => call<Message[]>(`/api/studios/${s}/clients/${c}/messages`),
  sendClientMessage: (s: string, c: string, body: string) => post<Message[]>(`/api/studios/${s}/clients/${c}/messages`, { body }),
  reviews: (s: string, p: string) => call<RoomReview[]>(`/api/studios/${s}/projects/${p}/reviews`),
  // Boards
  directionCatalogue: () => call<Direction[]>('/api/moodboard-directions'),
  boards: (s: string, client?: string) => call<BoardSummary[]>(`/api/studios/${s}/boards${client ? `?client=${client}` : ''}`),
  createBoard: (s: string, v: { title?: string; client_id?: string; project_id?: string }) => post<Board>(`/api/studios/${s}/boards`, v),
  generateBoard: (s: string, client_id: string, project_id?: string) => post<Board>(`/api/studios/${s}/boards/generate`, { client_id, project_id }),
  board: (s: string, id: string) => call<Board>(`/api/studios/${s}/boards/${id}`),
  renameBoard: (s: string, id: string, title: string) => call<Board>(`/api/studios/${s}/boards/${id}`, { method: 'PUT', body: JSON.stringify({ title }) }),
  deleteBoard: (s: string, id: string) => call(`/api/studios/${s}/boards/${id}`, { method: 'DELETE' }),
  shareBoard: (s: string, id: string) => post<Board>(`/api/studios/${s}/boards/${id}/share`, {}),
  addBoardItem: (s: string, id: string, url: string, direction?: string | null) => post<Board>(`/api/studios/${s}/boards/${id}/items`, { url, direction }),
  deleteBoardItem: (s: string, id: string, item: string) => call<Board>(`/api/studios/${s}/boards/${id}/items/${item}`, { method: 'DELETE' }),
  addDirection: (s: string, id: string, key: string) => post<Board>(`/api/studios/${s}/boards/${id}/directions`, { key }),
  deleteDirection: (s: string, id: string, key: string) => call<Board>(`/api/studios/${s}/boards/${id}/directions/${key}`, { method: 'DELETE' }),
  moreImages: (s: string, id: string, key: string) => post<Board>(`/api/studios/${s}/boards/${id}/directions/${key}/more`, {}),
  roomBoard: (id: string) => call<Board>(`/api/room/boards/${id}`),
  vote: (id: string, item: string, vote: 'like' | 'dislike' | null, comment?: string) => post<Board>(`/api/room/boards/${id}/items/${item}/vote`, { vote, comment }),
  chooseDirection: (id: string, direction: string, comment: string) => post<Board>(`/api/room/boards/${id}/choose`, { direction, comment }),
  // Brand Hub
  brandHub: (s: string, c: string) => call<BrandHub>(`/api/studios/${s}/clients/${c}/brand-hub`),
  createBrandHub: (s: string, c: string) => post<BrandHub>(`/api/studios/${s}/clients/${c}/brand-hub`, {}),
  saveBrandHub: (s: string, c: string, v: { brand_name: string; doc: HubDoc }) =>
    call<BrandHub>(`/api/studios/${s}/clients/${c}/brand-hub`, { method: 'PUT', body: JSON.stringify(v) }),
  publishBrandHub: (s: string, c: string, password: string | null) => post<BrandHub>(`/api/studios/${s}/clients/${c}/brand-hub/publish`, { password }),
  unpublishBrandHub: (s: string, c: string) => post<BrandHub>(`/api/studios/${s}/clients/${c}/brand-hub/unpublish`, {}),
  roomBrandHub: () => call<BrandHub>('/api/room/brand-hub'),
  publicBrandHub: (token: string, password?: string) =>
    call<BrandHub>(`/api/public/brand/${token}`, { headers: password ? { 'x-brand-password': password } : {} }),
  // Tâches et agenda
  members: (s: string) => call<Member[]>(`/api/studios/${s}/members`),
  tasks: (s: string, client?: string) => call<{ tasks: Task[]; process: ProcessTask[] }>(`/api/studios/${s}/tasks${client ? `?client=${client}` : ''}`),
  createTask: (s: string, v: Partial<TaskInput> & { title: string }) => post<Task>(`/api/studios/${s}/tasks`, v),
  updateTask: (s: string, id: string, v: TaskInput) => call<Task>(`/api/studios/${s}/tasks/${id}`, { method: 'PUT', body: JSON.stringify(v) }),
  deleteTask: (s: string, id: string) => call(`/api/studios/${s}/tasks/${id}`, { method: 'DELETE' }),
  agenda: (s: string, from: string, to: string) => call<{ events: CalEvent[]; markers: Marker[] }>(`/api/studios/${s}/agenda?from=${from}&to=${to}`),
  createEvent: (s: string, v: EventInput) => post<CalEvent>(`/api/studios/${s}/events`, v),
  updateEvent: (s: string, id: string, v: EventInput) => call<CalEvent>(`/api/studios/${s}/events/${id}`, { method: 'PUT', body: JSON.stringify(v) }),
  deleteEvent: (s: string, id: string) => call(`/api/studios/${s}/events/${id}`, { method: 'DELETE' }),
  icalLink: (s: string) => call<{ path: string }>(`/api/studios/${s}/ical`),
  setStep: (s: string, p: string, key: string, status: StepStatus) =>
    post<ProjectDetail>(`/api/studios/${s}/projects/${p}/steps/${key}/status`, { status }),
}
