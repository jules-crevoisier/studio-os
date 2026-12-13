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
export interface TemplateStep {
  key: string
  title: string
  stage: string
  kind: string
  audience: 'client' | 'studio'
  form?: string
}
export interface ProcessTemplate { id: string; name: string; stages: string[]; steps: TemplateStep[] }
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

async function call<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(path, {
    ...init,
    headers: { 'content-type': 'application/json', ...init?.headers },
  })
  const body = await res.json().catch(() => ({}))
  if (!res.ok) throw new Error(body.error ?? `Erreur ${res.status}`)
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
  templates: () => call<ProcessTemplate[]>('/api/templates'),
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
  markPaid: (s: string, id: string) => post<Invoice>(`/api/studios/${s}/invoices/${id}/paid`, {}),
  setStep: (s: string, p: string, key: string, status: StepStatus) =>
    post<ProjectDetail>(`/api/studios/${s}/projects/${p}/steps/${key}/status`, { status }),
}
