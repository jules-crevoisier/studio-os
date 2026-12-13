import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import './styles.css'
import App from './App.tsx'
import Quiz from './Quiz.tsx'

// Lien public d'un questionnaire client : /f/<token>
const quiz = location.pathname.match(/^\/f\/([a-f0-9]{48})$/)

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    {quiz ? <Quiz token={quiz[1]} /> : <App />}
  </StrictMode>,
)
