import { useState, useEffect } from 'react'
import api from '../../api/client'

interface OrgStats {
  id: string
  name: string
  description: string | null
  created_at: string
  member_count: number
  active_docs: number
  admin_count: number
}

export default function Organizations() {
  const [orgs, setOrgs] = useState<OrgStats[]>([])
  const [loading, setLoading] = useState(true)
  const [showForm, setShowForm] = useState(false)
  const [form, setForm] = useState({ name: '', description: '' })
  const [error, setError] = useState('')
  const [creating, setCreating] = useState(false)
  const [inviteLinks, setInviteLinks] = useState<Record<string, string>>({})
  const [generatingLink, setGeneratingLink] = useState<string | null>(null)

  const fetchOrgs = async () => {
    try {
      const res = await api.get('/organizations?limit=100')
      const items = res.data.items || []

      // fetch stats for each org
      const withStats = await Promise.all(
        items.map(async (org: any) => {
          try {
            const membersRes = await api.get(`/members?org_id=${org.id}&limit=1`)
            const docsRes = await api.get(`/documents/company?limit=100`)

            const totalMembers = membersRes.data.total || 0

            // count active docs assigned to this org
            const allDocs = docsRes.data.items || []
            const activeDocs = allDocs.filter((d: any) => d.status === 'active').length

            return {
              ...org,
              member_count: totalMembers,
              active_docs: activeDocs,
              admin_count: 0,
            }
          } catch {
            return { ...org, member_count: 0, active_docs: 0, admin_count: 0 }
          }
        })
      )

      setOrgs(withStats)
    } catch {
      setError('Failed to load organizations')
    } finally {
      setLoading(false)
    }
  }

  useEffect(() => { fetchOrgs() }, [])

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault()
    setCreating(true)
    setError('')
    try {
      await api.post('/organizations', form)
      setForm({ name: '', description: '' })
      setShowForm(false)
      fetchOrgs()
    } catch (err: any) {
      setError(err.response?.data?.error || 'Failed to create organization')
    } finally {
      setCreating(false)
    }
  }
  const handleGenerateLink = async (orgId: string) => {
    setGeneratingLink(orgId)
    try {
      const res = await api.post(`/organizations/${orgId}/invite-link`)
      setInviteLinks(prev => ({ ...prev, [orgId]: res.data.invite_link }))
    } catch (err: any) {
      setError(err.response?.data?.error || 'Failed to generate link')
    } finally {
      setGeneratingLink(null)
    }
  }

  return (
    <div>
      {/* Header */}
      <div className="flex items-center justify-between mb-6">
        <div>
          <h2 className="text-xl font-semibold text-gray-900">Organizations</h2>
          <p className="text-sm text-gray-500 mt-1">Manage your company's teams</p>
        </div>
        <button
          onClick={() => setShowForm(!showForm)}
          className="bg-blue-600 text-white px-4 py-2 rounded-lg text-sm font-medium hover:bg-blue-700 transition-colors"
        >
          {showForm ? 'Cancel' : '+ New Organization'}
        </button>
      </div>

      {/* Create form */}
      {showForm && (
        <div className="bg-white border border-gray-200 rounded-xl p-5 mb-6">
          <h3 className="text-sm font-semibold text-gray-900 mb-4">Create organization</h3>
          {error && (
            <div className="bg-red-50 text-red-600 text-sm px-3 py-2 rounded-lg mb-3">{error}</div>
          )}
          <form onSubmit={handleCreate} className="space-y-3">
            <div>
              <label className="block text-sm font-medium text-gray-700 mb-1">Name</label>
              <input
                value={form.name}
                onChange={e => setForm({ ...form, name: e.target.value })}
                required
                className="w-full border border-gray-300 rounded-lg px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
                placeholder="Engineering"
              />
            </div>
            <div>
              <label className="block text-sm font-medium text-gray-700 mb-1">
                Description (optional)
              </label>
              <input
                value={form.description}
                onChange={e => setForm({ ...form, description: e.target.value })}
                className="w-full border border-gray-300 rounded-lg px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
                placeholder="Engineering team"
              />
            </div>
            <button
              type="submit"
              disabled={creating}
              className="bg-blue-600 text-white px-4 py-2 rounded-lg text-sm font-medium hover:bg-blue-700 disabled:opacity-50 transition-colors"
            >
              {creating ? 'Creating...' : 'Create'}
            </button>
          </form>
        </div>
      )}

      {/* List */}
      {loading ? (
        <div className="text-sm text-gray-500">Loading...</div>
      ) : orgs.length === 0 ? (
        <div className="bg-white border border-gray-200 rounded-xl p-8 text-center">
          <p className="text-gray-500 text-sm">No organizations yet. Create your first one.</p>
        </div>
      ) : (
        <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
          {orgs.map(org => (
            <div key={org.id} className="bg-white border border-gray-200 rounded-xl p-5">
              <div className="flex items-start justify-between mb-4">
                <div>
                  <h3 className="font-semibold text-gray-900">{org.name}</h3>
                  {org.description && (
                    <p className="text-sm text-gray-500 mt-0.5">{org.description}</p>
                  )}
                  <p className="text-xs text-gray-400 mt-1">
                    Created {new Date(org.created_at).toLocaleDateString()}
                  </p>
                </div>
              </div>

              {/* Stats row */}
              <div className="grid grid-cols-3 gap-3">
                <div className="bg-blue-50 rounded-lg p-3 text-center">
                  <p className="text-2xl font-bold text-blue-600">{org.member_count}</p>
                  <p className="text-xs text-blue-500 mt-0.5">Members</p>
                </div>
                <div className="bg-orange-50 rounded-lg p-3 text-center">
                  <p className="text-2xl font-bold text-orange-500">{org.active_docs}</p>
                  <p className="text-xs text-orange-400 mt-0.5">Active Docs</p>
                </div>
                <div className="bg-purple-50 rounded-lg p-3 text-center">
                  <p className="text-2xl font-bold text-purple-600">{org.admin_count}</p>
                  <p className="text-xs text-purple-500 mt-0.5">Admins</p>
                </div>
              </div>
              {/* Invite link */}
              <div className="mt-4 pt-4 border-t border-gray-100">
                {inviteLinks[org.id] ? (
                  <div className="bg-blue-50 border border-blue-200 rounded-lg p-3">
                    <p className="text-xs font-medium text-blue-700 mb-1">
                      Invite link (valid 7 days):
                    </p>
                    <p className="text-xs text-blue-600 break-all mb-2">
                      {inviteLinks[org.id]}
                    </p>
                    <button
                      onClick={() => navigator.clipboard.writeText(inviteLinks[org.id])}
                      className="text-xs text-blue-700 underline hover:text-blue-900"
                    >
                      Copy link
                    </button>
                  </div>
                ) : (
                  <button
                    onClick={() => handleGenerateLink(org.id)}
                    disabled={generatingLink === org.id}
                    className="w-full text-sm text-blue-600 border border-blue-200 rounded-lg py-2 hover:bg-blue-50 disabled:opacity-50 transition-colors"
                  >
                    {generatingLink === org.id ? 'Generating...' : '🔗 Generate Invite Link'}
                  </button>
                )}
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  )
}