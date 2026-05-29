import type { ReactNode } from 'react'
import PublicHeader from './PublicHeader'
import Footer from './Footer'

interface AuthLayoutProps {
  children: ReactNode
  title?: string
  subtitle?: string
}

export default function AuthLayout({ children, title, subtitle }: AuthLayoutProps) {
  return (
    <div className="flex min-h-screen flex-col bg-slate-50">
      <PublicHeader />

      <main className="relative flex flex-1 items-center justify-center overflow-hidden px-4 py-12 sm:px-6">
        {/* decorative background */}
        <div
          aria-hidden="true"
          className="pointer-events-none absolute inset-0 bg-hero-grid [background-size:24px_24px] opacity-60"
        />
        <div
          aria-hidden="true"
          className="pointer-events-none absolute -top-24 left-1/2 h-72 w-[40rem] -translate-x-1/2 rounded-full bg-brand-200/40 blur-3xl"
        />
        <div
          aria-hidden="true"
          className="pointer-events-none absolute -bottom-32 right-0 h-72 w-72 rounded-full bg-accent-100 blur-3xl"
        />

        <div className="relative grid w-full max-w-5xl gap-10 lg:grid-cols-2 lg:items-center">
          {/* Marketing side */}
          <div className="hidden lg:block">
            <span className="inline-flex items-center gap-2 rounded-full border border-brand-200 bg-white/70 px-3 py-1 text-xs font-medium text-brand-700 shadow-sm backdrop-blur">
              <span className="h-1.5 w-1.5 rounded-full bg-brand-500" />
              Trusted by modern teams
            </span>
            <h2 className="mt-4 text-4xl font-bold tracking-tight text-slate-900">
              Sign documents with{' '}
              <span className="bg-gradient-to-r from-brand-600 to-accent-600 bg-clip-text text-transparent">
                cryptographic confidence
              </span>
            </h2>
            <p className="mt-4 max-w-md text-base text-slate-600">
              SignTrust gives your organization tamper-evident digital signatures,
              centralized policy controls, and a full audit trail — out of the box.
            </p>

            <ul className="mt-8 space-y-3 text-sm text-slate-700">
              {[
                'End-to-end encrypted document storage',
                'Ed25519 cryptographic signatures',
                'Role-based access for admins and members',
                'Verifiable, exportable audit log',
              ].map((f) => (
                <li key={f} className="flex items-start gap-3">
                  <span className="mt-0.5 inline-flex h-5 w-5 flex-none items-center justify-center rounded-full bg-brand-100 text-brand-700">
                    <svg viewBox="0 0 20 20" fill="currentColor" className="h-3 w-3">
                      <path fillRule="evenodd" d="M16.7 5.3a1 1 0 010 1.4l-7.5 7.5a1 1 0 01-1.4 0L3.3 9.7a1 1 0 011.4-1.4L8.5 12 15.3 5.3a1 1 0 011.4 0z" clipRule="evenodd" />
                    </svg>
                  </span>
                  <span>{f}</span>
                </li>
              ))}
            </ul>
          </div>

          {/* Form side */}
          <div className="card mx-auto w-full max-w-md p-8">
            {(title || subtitle) && (
              <div className="mb-6 text-center">
                {title && <h1 className="text-2xl font-bold tracking-tight text-slate-900">{title}</h1>}
                {subtitle && <p className="mt-1 text-sm text-slate-500">{subtitle}</p>}
              </div>
            )}
            {children}
          </div>
        </div>
      </main>

      <Footer compact />
    </div>
  )
}
