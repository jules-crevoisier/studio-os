import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import './styles.css'
import App from './App.tsx'
import Quiz from './Quiz.tsx'
import { PublicContract, PublicInvoice } from './pages/PublicDocs.tsx'

// Lien public d'un questionnaire client : /f/<token>
const quiz = location.pathname.match(/^\/f\/([a-f0-9]{48})$/)
const contract = location.pathname.match(/^\/c\/([a-f0-9]{48})$/)
const invoice = location.pathname.match(/^\/i\/([a-f0-9]{48})$/)

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    {quiz ? <Quiz token={quiz[1]} /> : contract ? <PublicContract token={contract[1]} /> : invoice ? <PublicInvoice token={invoice[1]} /> : <App />}
  </StrictMode>,
)
