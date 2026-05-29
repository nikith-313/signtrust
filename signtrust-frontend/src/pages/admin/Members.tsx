import { useState, useEffect } from 'react'
import api from '../../api/client'

interface Org {
  id: string
  name: string
}

interface Member {
  user_id: string
  email: string
  full_name: string
  role: string
  status: string
  created_at: string
  organizations: { id: string; name: string }[]
}

export default function Members() {
  const [members, setMembers] = useState<Member[]>([])
  const [orgs, setOrgs] = useState<Org[]>([])
  const [loading, setLoading] = useState(true)
  const [showForm, setShowForm] = useState(false)
  const [error, setError] = useState('')
  const [success, setSuccess] = useState('')
  const [creating, setCreating] = useState(false)
  const [inviteLink, setInviteLink] = useState('')

  const [form, setForm] = useState({
    email: '',
    full_name: '',
    role: 'member',
    org_id: '',
  })

  const fetchData = async () => {
    try {
      const [membersRes, orgsRes] = await Promise.all([
        api.get('/members'),
        api.get('/organizations'),
      ])
      setMembers(membersRes.data.items || [])
      setOrgs(orgsRes.data.items || [])
    } catch {
      setError('Failed to load data')
    } finally {
      setLoading(false)
    }
  }

  useEffect(() => { fetchData() }, [])

  const handleInvite = async (e: React.FormEvent) => {
    e.preventDefault()
    setCreating(true)
    setError('')
    setSuccess('')
    setInviteLink('')
    try {
      const res = await api.post('/organizations/invite', form)
      const userId = res.data.user_id

      // generate invite token
      const tokenRes = await api.post(`/members/${userId}/invite-token`)
      setInviteLink(tokenRes.data.invite_link)
      setSuccess(`${form.email} invited successfully`)
      setForm({ email: '', full_name: '', role: 'member', org_id: '' })
      fetchData()
    } catch (err: any) {
      setError(err.response?.data?.error || 'Failed to invite member')
    } finally {
      setCreating(false)
    }
  }

  const handleDeactivate = async (userId: string, name: string) => {
    if (!confirm(`Deactivate ${name}?`)) return
    try {
      await api.post(`/members/${userId}/deactivate`)
      fetchData()
    } catch (err: any) {
      setError(err.response?.data?.error || 'Failed to deactivate')
    }
  }

  const roleColor = (role: string) => {
    if (role === 'top_admin') return 'bg-purple-50 text-purple-700'
    if (role === 'admin') return 'bg-blue-50 text-blue-700'
    return 'bg-gray-100 text-gray-600'
  }

  return (
    <div>
      {/* Header */}
      <div className="flex items-center justify-between mb-6">
        <div>
          <h2 className="text-xl font-semibold text-gray-900">Members</h2>
          <p className="text-sm text-gray-500 mt-1">Manage your team</p>
        </div>
        <button
          onClick={() => { setShowForm(!showForm); setInviteLink(''); setSuccess('') }}
          className="bg-blue-600 text-white px-4 py-2 rounded-lg text-sm font-medium hover:bg-blue-700 transition-colors"
        >
          {showForm ? 'Cancel' : '+ Invite Member'}
        </button>
      </div>

      {/* Invite form */}
      {showForm && (
        <div className="bg-white border border-gray-200 rounded-xl p-5 mb-6">
          <h3 className="text-sm font-semibold text-gray-900 mb-4">Invite member</h3>

          {error && (
            <div className="bg-red-50 text-red-600 text-sm px-3 py-2 rounded-lg mb-3">{error}</div>
          )}
          {success && (
            <div className="bg-green-50 text-green-700 text-sm px-3 py-2 rounded-lg mb-3">{success}</div>
          )}
          {inviteLink && (
            <div className="bg-blue-50 border border-blue-200 rounded-lg p-3 mb-3">
              <p className="text-xs font-medium text-blue-700 mb-1">Invite link (share this):</p>
              <p className="text-xs text-blue-600 break-all">{inviteLink}</p>
              <button
                onClick={() => navigator.clipboard.writeText(inviteLink)}
                className="mt-2 text-xs text-blue-700 underline"
              >
                Copy link
              </button>
            </div>
          )}

          <form onSubmit={handleInvite} className="space-y-3">
            <div className="grid grid-cols-2 gap-3">
              <div>
                <label className="block text-sm font-medium text-gray-700 mb-1">Full name</label>
                <input
                  value={form.full_name}
                  onChange={e => setForm({ ...form, full_name: e.target.value })}
                  required
                  className="w-full border border-gray-300 rounded-lg px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
                  placeholder="Jane Doe"
                />
              </div>
              <div>
                <label className="block text-sm font-medium text-gray-700 mb-1">Email</label>
                <input
                  type="email"
                  value={form.email}
                  onChange={e => setForm({ ...form, email: e.target.value })}
                  required
                  className="w-full border border-gray-300 rounded-lg px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
                  placeholder="jane@company.com"
                />
              </div>
            </div>
            <div className="grid grid-cols-2 gap-3">
              <div>
                <label className="block text-sm font-medium text-gray-700 mb-1">Role</label>
                <select
                  value={form.role}
                  onChange={e => setForm({ ...form, role: e.target.value })}
                  className="w-full border border-gray-300 rounded-lg px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
                >
                  <option value="member">Member</option>
                  <option value="admin">Admin</option>
                </select>
              </div>
              <div>
                <label className="block text-sm font-medium text-gray-700 mb-1">Organization</label>
                <select
                  value={form.org_id}
                  onChange={e => setForm({ ...form, org_id: e.target.value })}
                  required
                  className="w-full border border-gray-300 rounded-lg px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
                >
                  <option value="">Select org</option>
                  {orgs.map(o => (
                    <option key={o.id} value={o.id}>{o.name}</option>
                  ))}
                </select>
              </div>
            </div>
            <button
              type="submit"
              disabled={creating}
              className="bg-blue-600 text-white px-4 py-2 rounded-lg text-sm font-medium hover:bg-blue-700 disabled:opacity-50 transition-colors"
            >
              {creating ? 'Inviting...' : 'Send Invite'}
            </button>
          </form>
        </div>
      )}

      {/* Members list */}
      {loading ? (
        <div className="text-sm text-gray-500">Loading...</div>
      ) : members.length === 0 ? (
        <div className="bg-white border border-gray-200 rounded-xl p-8 text-center">
          <p className="text-gray-500 text-sm">No members yet. Invite your first one.</p>
        </div>
      ) : (
        <div className="bg-white border border-gray-200 rounded-xl overflow-hidden">
          <table className="w-full text-sm">
            <thead className="bg-gray-50 border-b border-gray-200">
              <tr>
                <th className="text-left px-5 py-3 text-xs font-medium text-gray-500 uppercase">Name</th>
                <th className="text-left px-5 py-3 text-xs font-medium text-gray-500 uppercase">Email</th>
                <th className="text-left px-5 py-3 text-xs font-medium text-gray-500 uppercase">Role</th>
                <th className="text-left px-5 py-3 text-xs font-medium text-gray-500 uppercase">Organizations</th>
                <th className="text-left px-5 py-3 text-xs font-medium text-gray-500 uppercase">Status</th>
                <th className="px-5 py-3"></th>
              </tr>
            </thead>
            <tbody className="divide-y divide-gray-100">
              {members.map(m => (
                <tr key={m.user_id} className="hover:bg-gray-50">
                  <td className="px-5 py-3 font-medium text-gray-900">{m.full_name}</td>
                  <td className="px-5 py-3 text-gray-500">{m.email}</td>
                  <td className="px-5 py-3">
                    <span className={`px-2 py-1 rounded-full text-xs font-medium ${roleColor(m.role)}`}>
                      {m.role.replace('_', ' ')}
                    </span>
                  </td>
                  <td className="px-5 py-3 text-gray-500">
                    {m.organizations.map(o => o.name).join(', ') || '—'}
                  </td>
                  <td className="px-5 py-3">
                    <span className={`px-2 py-1 rounded-full text-xs font-medium ${
                      m.status === 'active' ? 'bg-green-50 text-green-700' : 'bg-red-50 text-red-600'
                    }`}>
                      {m.status}
                    </span>
                  </td>
                  <td className="px-5 py-3 text-right">
                    {m.status === 'active' && m.role !== 'top_admin' && (
                      <button
                        onClick={() => handleDeactivate(m.user_id, m.full_name)}
                        className="text-xs text-red-500 hover:text-red-700"
                      >
                        Deactivate
                      </button>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  )
}