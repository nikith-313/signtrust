import Logo from './Logo'

export default function Footer({ compact = false }: { compact?: boolean }) {
  const year = new Date().getFullYear()

  if (compact) {
    return (
      <footer className="border-t border-slate-200 bg-white">
        <div className="mx-auto flex max-w-7xl flex-col items-center justify-between gap-2 px-6 py-4 text-xs text-slate-500 sm:flex-row">
          <span>&copy; {year} SignTrust. All rights reserved.</span>
          <span className="flex items-center gap-4">
            <a href="#" className="hover:text-brand-700">Privacy</a>
            <a href="#" className="hover:text-brand-700">Terms</a>
            <a href="#" className="hover:text-brand-700">Security</a>
            <span className="hidden items-center gap-1.5 sm:inline-flex">
              <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-green-500" />
              All systems normal
            </span>
          </span>
        </div>
      </footer>
    )
  }

  return (
    <footer className="border-t border-slate-200 bg-slate-50">
      <div className="mx-auto max-w-6xl px-4 py-12 sm:px-6">
        <div className="grid grid-cols-1 gap-10 md:grid-cols-4">
          <div className="md:col-span-2">
            <Logo to={undefined as any} />
            <p className="mt-3 max-w-sm text-sm text-slate-600">
              Secure, verifiable digital document signing for modern teams.
              Cryptographically signed, audit-ready, and built for compliance.
            </p>
            <div className="mt-4 inline-flex items-center gap-2 rounded-full border border-slate-200 bg-white px-3 py-1 text-xs font-medium text-slate-600">
              <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-green-500" />
              All systems operational
            </div>
          </div>

          <div>
            <h4 className="text-xs font-semibold uppercase tracking-wider text-slate-500">Product</h4>
            <ul className="mt-3 space-y-2 text-sm text-slate-600">
              <li><a href="#" className="hover:text-brand-700">Features</a></li>
              <li><a href="#" className="hover:text-brand-700">Pricing</a></li>
              <li><a href="#" className="hover:text-brand-700">Integrations</a></li>
              <li><a href="#" className="hover:text-brand-700">Changelog</a></li>
            </ul>
          </div>

          <div>
            <h4 className="text-xs font-semibold uppercase tracking-wider text-slate-500">Company</h4>
            <ul className="mt-3 space-y-2 text-sm text-slate-600">
              <li><a href="#" className="hover:text-brand-700">About</a></li>
              <li><a href="#" className="hover:text-brand-700">Security</a></li>
              <li><a href="#" className="hover:text-brand-700">Privacy</a></li>
              <li><a href="mailto:support@signtrust.app" className="hover:text-brand-700">Contact</a></li>
            </ul>
          </div>
        </div>

        <div className="mt-10 flex flex-col items-center justify-between gap-3 border-t border-slate-200 pt-6 text-xs text-slate-500 sm:flex-row">
          <span>&copy; {year} SignTrust. All rights reserved.</span>
          <span className="flex items-center gap-2">
            <span className="rounded-md bg-white px-2 py-1 font-semibold text-slate-600 ring-1 ring-slate-200">SOC 2</span>
            <span className="rounded-md bg-white px-2 py-1 font-semibold text-slate-600 ring-1 ring-slate-200">GDPR</span>
            <span className="rounded-md bg-white px-2 py-1 font-semibold text-slate-600 ring-1 ring-slate-200">eIDAS</span>
          </span>
        </div>
      </div>
    </footer>
  )
}
