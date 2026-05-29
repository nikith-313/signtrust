import { Routes, Route, Link, useLocation } from 'react-router-dom'
import { useAuth } from '../context/AuthContext'
import api from '../api/client'
import Organizations from './admin/Organizations'
import Members from './admin/Members'
import Documents from './admin/Documents'
import Inbox from './member/Inbox'
import History from './member/History'
import { PieChart, Pie, Cell, BarChart, Bar, XAxis, YAxis, Tooltip, ResponsiveContainer, Legend } from 'recharts'
import AdminDashboard from './admin/AdminDashboard'
import Profile from './Profile'
import Verify from './admin/Verify'
import AppHeader from '../components/AppHeader'
import Footer from '../components/Footer'

import { useEffect, useState, type ReactNode } from 'react'



interface Stats {
  org_count: number
  member_count: number
  doc_count: number
  sig_count: number
  pending_count: number
  signed_count: number
  documents: {
    id: string
    title: string
    required: number
    signed: number
    percentage: number
  }[]
}

function Home() {
  const { user } = useAuth()
  const [stats, setStats] = useState<Stats | null>(null)
  const [loading, setLoading] = useState(true)

  useEffect(() => {
    if (user?.role === 'member') return
    api.get('/stats')
      .then(res => setStats(res.data))
      .catch(() => { })
      .finally(() => setLoading(false))
  }, [user])

  if (user?.role === 'member') {
    return (
      <div className="rounded-2xl bg-brand-gradient p-8 text-white shadow-soft">
        <h2 className="text-2xl font-bold">Welcome back</h2>
        <p className="mt-2 text-sm text-brand-100">Check your inbox for documents waiting on your signature.</p>
        <Link
          to="/inbox"
          className="mt-5 inline-flex items-center gap-2 rounded-lg bg-white/15 px-4 py-2 text-sm font-medium text-white backdrop-blur transition hover:bg-white/25"
        >
          Open inbox
          <svg viewBox="0 0 20 20" fill="currentColor" className="h-4 w-4">
            <path fillRule="evenodd" d="M7.3 14.7a1 1 0 010-1.4L10.6 10 7.3 6.7a1 1 0 011.4-1.4l4 4a1 1 0 010 1.4l-4 4a1 1 0 01-1.4 0z" clipRule="evenodd" />
          </svg>
        </Link>
      </div>
    )
  }

  if (loading) return <div className="text-sm text-slate-500">Loading...</div>
  if (!stats) return <div className="text-sm text-slate-500">Failed to load stats</div>

  const signingData = [
    { name: 'Signed', value: Number(stats.signed_count), color: '#22c55e' },
    { name: 'Pending', value: Number(stats.pending_count), color: '#f97316' },
  ]

  const barData = stats.documents.map(d => ({
    name: d.title.length > 20 ? d.title.slice(0, 20) + '...' : d.title,
    Signed: Number(d.signed),
    Required: Number(d.required),
    Percentage: Number(d.percentage),
  }))

  const statCards = [
    { label: 'Organizations', value: stats.org_count, accent: 'from-brand-500 to-brand-700', icon: 'M3 7l9-4 9 4-9 4-9-4zm0 6l9 4 9-4M3 17l9 4 9-4' },
    { label: 'Members', value: stats.member_count, accent: 'from-sky-500 to-blue-600', icon: 'M9 12a4 4 0 100-8 4 4 0 000 8zm-6 9c0-3 3-5 6-5s6 2 6 5m4-13a3 3 0 110 6m3 7c0-2-2-3.5-4-4' },
    { label: 'Documents', value: stats.doc_count, accent: 'from-violet-500 to-fuchsia-600', icon: 'M7 4h7l5 5v11a2 2 0 01-2 2H7a2 2 0 01-2-2V6a2 2 0 012-2zm7 0v5h5' },
    { label: 'Total Signatures', value: stats.sig_count, accent: 'from-emerald-500 to-teal-600', icon: 'M5 13l4 4L19 7' },
  ]

  return (
    <div>
      <div className="mb-8">
        <h2 className="text-2xl font-bold tracking-tight text-slate-900">Dashboard</h2>
        <p className="mt-1 text-sm text-slate-500">An overview of your organization's signing activity.</p>
      </div>

      {/* Stats cards */}
      <div className="mb-8 grid grid-cols-2 gap-4 lg:grid-cols-4">
        {statCards.map((c) => (
          <div key={c.label} className="card relative overflow-hidden p-5">
            <div className={`absolute inset-x-0 top-0 h-1 bg-gradient-to-r ${c.accent}`} />
            <div className="flex items-start justify-between">
              <div>
                <p className="text-xs font-semibold uppercase tracking-wider text-slate-500">{c.label}</p>
                <p className="mt-2 text-3xl font-bold text-slate-900">{c.value.toString()}</p>
              </div>
              <span className={`inline-flex h-10 w-10 items-center justify-center rounded-xl bg-gradient-to-br ${c.accent} text-white shadow-soft`}>
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" className="h-5 w-5">
                  <path d={c.icon} />
                </svg>
              </span>
            </div>
          </div>
        ))}
      </div>

      {/* Charts row */}
      <div className="mb-8 grid grid-cols-1 gap-6 lg:grid-cols-2">

        {/* Pie chart — signing status */}
        <div className="card p-5">
          <h3 className="mb-4 text-sm font-semibold text-slate-900">Signing Status</h3>
          {stats.signed_count === 0 && stats.pending_count === 0 ? (
            <p className="py-8 text-center text-sm text-slate-400">No signing requests yet</p>
          ) : (
            <ResponsiveContainer width="100%" height={220}>
              <PieChart>
                <Pie
                  data={signingData}
                  cx="50%"
                  cy="50%"
                  innerRadius={60}
                  outerRadius={90}
                  paddingAngle={3}
                  dataKey="value"
                >
                  {signingData.map((entry, index) => (
                    <Cell key={index} fill={entry.color} />
                  ))}
                </Pie>
                <Tooltip />
                <Legend />
              </PieChart>
            </ResponsiveContainer>
          )}
          <div className="mt-2 flex justify-center gap-6">
            <div className="text-center">
              <p className="text-2xl font-bold text-green-600">{stats.signed_count.toString()}</p>
              <p className="text-xs text-slate-500">Signed</p>
            </div>
            <div className="text-center">
              <p className="text-2xl font-bold text-orange-500">{stats.pending_count.toString()}</p>
              <p className="text-xs text-slate-500">Pending</p>
            </div>
            {(Number(stats.signed_count) + Number(stats.pending_count)) > 0 && (
              <div className="text-center">
                <p className="text-2xl font-bold text-brand-600">
                  {Math.round((Number(stats.signed_count) / (Number(stats.signed_count) + Number(stats.pending_count))) * 100)}%
                </p>
                <p className="text-xs text-slate-500">Completion</p>
              </div>
            )}
          </div>
        </div>

        {/* Bar chart — per document progress */}
        <div className="card p-5">
          <h3 className="mb-4 text-sm font-semibold text-slate-900">Document Progress</h3>
          {barData.length === 0 ? (
            <p className="py-8 text-center text-sm text-slate-400">No documents yet</p>
          ) : (
            <ResponsiveContainer width="100%" height={220}>
              <BarChart data={barData} margin={{ top: 5, right: 10, left: -20, bottom: 5 }}>
                <XAxis dataKey="name" tick={{ fontSize: 11 }} />
                <YAxis tick={{ fontSize: 11 }} />
                <Tooltip />
                <Legend />
                <Bar dataKey="Signed" fill="#4f46e5" radius={[4, 4, 0, 0]} />
                <Bar dataKey="Required" fill="#e0e7ff" radius={[4, 4, 0, 0]} />
              </BarChart>
            </ResponsiveContainer>
          )}
        </div>
      </div>

      {/* Document progress table */}
      {stats.documents.length > 0 && (
        <div className="card p-5">
          <h3 className="mb-4 text-sm font-semibold text-slate-900">Document Completion</h3>
          <div className="space-y-3">
            {stats.documents.map(doc => (
              <div key={doc.id}>
                <div className="mb-1 flex items-center justify-between">
                  <span className="text-sm text-slate-700">{doc.title}</span>
                  <span className="text-sm font-medium text-slate-900">
                    {doc.signed.toString()}/{doc.required.toString()} ({doc.percentage.toString()}%)
                  </span>
                </div>
                <div className="h-2 w-full overflow-hidden rounded-full bg-slate-100">
                  <div
                    className="h-2 rounded-full bg-brand-gradient transition-all"
                    style={{ width: `${doc.percentage}%` }}
                  />
                </div>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  )
}
type NavIcon = ReactNode
interface NavItem { path: string; label: string; icon: NavIcon }

const icon = (d: string): NavIcon => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" className="h-4 w-4">
    <path d={d} />
  </svg>
)

export default function Dashboard() {
  const { user } = useAuth()
  const location = useLocation()
  const [mobileOpen, setMobileOpen] = useState(false)

  const isActive = (path: string) => location.pathname === path

  const navItems = (): NavItem[] => {
    const profile: NavItem = { path: '/profile', label: 'My Profile', icon: icon('M12 12a4 4 0 100-8 4 4 0 000 8zm0 2c-4 0-7 2-7 5v1h14v-1c0-3-3-5-7-5z') }

    if (user?.role === 'member') {
      return [
        { path: '/inbox', label: 'My Inbox', icon: icon('M4 7l8 6 8-6M4 7v10a2 2 0 002 2h12a2 2 0 002-2V7M4 7l2-2h12l2 2') },
        { path: '/history', label: 'Signed History', icon: icon('M12 8v4l3 2M12 21a9 9 0 110-18 9 9 0 010 18z') },
        profile,
      ]
    }
    if (user?.role === 'admin') {
      return [
        { path: '/dashboard', label: 'Dashboard', icon: icon('M3 12l9-9 9 9M5 10v10h14V10') },
        { path: '/documents', label: 'Documents', icon: icon('M7 4h7l5 5v11a2 2 0 01-2 2H7a2 2 0 01-2-2V6a2 2 0 012-2zm7 0v5h5') },
        { path: '/members', label: 'Members', icon: icon('M9 12a4 4 0 100-8 4 4 0 000 8zm-6 9c0-3 3-5 6-5s6 2 6 5m4-13a3 3 0 110 6m3 7c0-2-2-3.5-4-4') },
        { path: '/verify', label: 'Verify Signatures', icon: icon('M9 12l2 2 4-4m6 2a9 9 0 11-18 0 9 9 0 0118 0z') },
        profile,
      ]
    }
    return [
      { path: '/dashboard', label: 'Dashboard', icon: icon('M3 12l9-9 9 9M5 10v10h14V10') },
      { path: '/organizations', label: 'Organizations', icon: icon('M3 21h18M5 21V7l7-4 7 4v14M9 9h1m-1 4h1m4-4h1m-1 4h1') },
      { path: '/members', label: 'Members', icon: icon('M9 12a4 4 0 100-8 4 4 0 000 8zm-6 9c0-3 3-5 6-5s6 2 6 5m4-13a3 3 0 110 6m3 7c0-2-2-3.5-4-4') },
      { path: '/documents', label: 'Documents', icon: icon('M7 4h7l5 5v11a2 2 0 01-2 2H7a2 2 0 01-2-2V6a2 2 0 012-2zm7 0v5h5') },
      profile,
    ]
  }

  const items = navItems()

  return (
    <div className="flex min-h-screen flex-col bg-slate-50">
      <AppHeader onToggleSidebar={() => setMobileOpen(v => !v)} />

      <div className="flex flex-1">
        {/* Sidebar */}
        <aside
          className={`fixed inset-y-16 left-0 z-20 w-64 transform border-r border-slate-200 bg-white transition-transform lg:static lg:inset-y-0 lg:translate-x-0 ${mobileOpen ? 'translate-x-0' : '-translate-x-full lg:translate-x-0'}`}
        >
          <nav className="flex h-full flex-col px-3 py-5">
            <div className="px-2 pb-3 text-[10px] font-semibold uppercase tracking-wider text-slate-400">
              Workspace
            </div>
            <div className="space-y-1">
              {items.map((item) => {
                const active = isActive(item.path)
                return (
                  <Link
                    key={item.path}
                    to={item.path}
                    onClick={() => setMobileOpen(false)}
                    className={`group flex items-center gap-3 rounded-lg px-3 py-2 text-sm font-medium transition ${
                      active
                        ? 'bg-brand-50 text-brand-700 shadow-sm ring-1 ring-brand-100'
                        : 'text-slate-600 hover:bg-slate-50 hover:text-slate-900'
                    }`}
                  >
                    <span className={active ? 'text-brand-600' : 'text-slate-400 group-hover:text-slate-600'}>
                      {item.icon}
                    </span>
                    {item.label}
                    {active && <span className="ml-auto h-1.5 w-1.5 rounded-full bg-brand-500" />}
                  </Link>
                )
              })}
            </div>

            <div className="mt-auto rounded-xl bg-brand-soft p-4 text-xs text-slate-600">
              <p className="font-semibold text-slate-900">Need help?</p>
              <p className="mt-1 text-slate-600">
                Check our docs or contact support to get the most out of SignTrust.
              </p>
              <a
                href="mailto:support@signtrust.app"
                className="mt-3 inline-flex items-center gap-1 text-xs font-semibold text-brand-700 hover:underline"
              >
                Contact support →
              </a>
            </div>
          </nav>
        </aside>

        {mobileOpen && (
          <div
            className="fixed inset-0 z-10 bg-slate-900/30 lg:hidden"
            onClick={() => setMobileOpen(false)}
          />
        )}

        {/* Main content */}
        <main className="flex-1 px-4 py-6 sm:px-6 lg:px-8">
          <div className="mx-auto max-w-7xl">
            <Routes>
              <Route path="/dashboard" element={
                user?.role === 'admin' ? <AdminDashboard /> : <Home />
              } />
              <Route path="/" element={<Home />} />
              <Route path="/organizations" element={<Organizations />} />
              <Route path="/members" element={<Members />} />
              <Route path="/documents" element={<Documents />} />
              <Route path="/inbox" element={<Inbox />} />
              <Route path="/history" element={<History />} />
              <Route path="/profile" element={<Profile />} />
              <Route path="/admin-dashboard" element={<AdminDashboard />} />
              <Route path="/verify" element={<Verify />} />
            </Routes>
          </div>
        </main>
      </div>

      <Footer compact />
    </div>
  )
}