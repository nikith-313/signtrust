import { Link, useLocation } from 'react-router-dom'
import Logo from './Logo'

export default function PublicHeader() {
  const { pathname } = useLocation()
  const onLogin = pathname.startsWith('/login')

  return (
    <header className="sticky top-0 z-30 border-b border-slate-200/70 bg-white/80 backdrop-blur">
      <div className="mx-auto flex h-16 max-w-6xl items-center justify-between px-4 sm:px-6">
        <Logo to="/login" />

        <nav className="hidden items-center gap-6 text-sm font-medium text-slate-600 md:flex">
          <a href="#features" className="hover:text-brand-700 transition">Features</a>
          <a href="#security" className="hover:text-brand-700 transition">Security</a>
          <a href="mailto:support@signtrust.app" className="hover:text-brand-700 transition">Contact</a>
        </nav>

        <div className="flex items-center gap-2">
          {onLogin ? (
            <Link to="/register" className="btn-primary">Get started</Link>
          ) : (
            <>
              <Link
                to="/login"
                className="hidden text-sm font-medium text-slate-700 hover:text-brand-700 sm:inline-flex"
              >
                Sign in
              </Link>
              <Link to="/register" className="btn-primary">Create account</Link>
            </>
          )}
        </div>
      </div>
    </header>
  )
}
