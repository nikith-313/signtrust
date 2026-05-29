import { useState, useEffect } from 'react'
import { Link } from 'react-router-dom'
import api from '../../api/client'

export default function AdminDashboard() {
  const [stats, setStats] = useState<any>(null)
  const [loading, setLoading] = useState(true)

  useEffect(() => {
    api.get('/stats')
      .then(res => setStats(res.data))
      .catch(() => {})
      .finally(() => setLoading(false))
  }, [])

  if (loading) return <div className="text-sm text-gray-500">Loading...</div>

  return (
    <div>
      <h2 className="text-xl font-semibold text-gray-900 mb-6">Admin Dashboard</h2>

      {/* Quick stats */}
      <div className="grid grid-cols-2 gap-4 mb-8 lg:grid-cols-4">
        <div className="bg-white border border-gray-200 rounded-xl p-5">
          <p className="text-xs text-gray-500 uppercase font-medium mb-1">Documents</p>
          <p className="text-3xl font-bold text-gray-900">{stats?.doc_count || 0}</p>
        </div>
        <div className="bg-white border border-gray-200 rounded-xl p-5">
          <p className="text-xs text-gray-500 uppercase font-medium mb-1">Signatures</p>
          <p className="text-3xl font-bold text-green-600">{stats?.sig_count || 0}</p>
        </div>
        <div className="bg-white border border-gray-200 rounded-xl p-5">
          <p className="text-xs text-gray-500 uppercase font-medium mb-1">Pending</p>
          <p className="text-3xl font-bold text-orange-500">{stats?.pending_count || 0}</p>
        </div>
        <div className="bg-white border border-gray-200 rounded-xl p-5">
          <p className="text-xs text-gray-500 uppercase font-medium mb-1">Members</p>
          <p className="text-3xl font-bold text-blue-600">{stats?.member_count || 0}</p>
        </div>
      </div>

      {/* Quick actions */}
      <div className="grid grid-cols-1 gap-4 mb-8 lg:grid-cols-3">
        <Link to="/documents" className="bg-blue-600 text-white rounded-xl p-5 hover:bg-blue-700 transition-colors">
          <p className="font-semibold mb-1">Upload Document</p>
          <p className="text-sm text-blue-100">Upload a new PDF for signing</p>
        </Link>
        <Link to="/members" className="bg-white border border-gray-200 rounded-xl p-5 hover:bg-gray-50 transition-colors">
          <p className="font-semibold text-gray-900 mb-1">Manage Members</p>
          <p className="text-sm text-gray-500">Invite and manage team members</p>
        </Link>
        <Link to="/verify" className="bg-white border border-gray-200 rounded-xl p-5 hover:bg-gray-50 transition-colors">
          <p className="font-semibold text-gray-900 mb-1">Verify Signatures</p>
          <p className="text-sm text-gray-500">Check document signatures</p>
        </Link>
      </div>

      {/* Document progress */}
      {stats?.documents?.length > 0 && (
        <div className="bg-white border border-gray-200 rounded-xl p-5">
          <h3 className="text-sm font-semibold text-gray-900 mb-4">Document Progress</h3>
          <div className="space-y-3">
            {stats.documents.map((doc: any) => (
              <div key={doc.id}>
                <div className="flex items-center justify-between mb-1">
                  <span className="text-sm text-gray-700">{doc.title}</span>
                  <span className="text-sm font-medium text-gray-900">
                    {doc.signed}/{doc.required} ({doc.percentage}%)
                  </span>
                </div>
                <div className="w-full bg-gray-100 rounded-full h-2">
                  <div
                    className="bg-blue-600 h-2 rounded-full transition-all"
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