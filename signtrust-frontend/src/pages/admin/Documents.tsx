import { useState, useEffect } from 'react'
import api from '../../api/client'

interface Org {
  id: string
  name: string
}

interface Document {
  id: string
  title: string
  description: string | null
  file_hash: string
  status: string
  created_at: string
  deadline: string | null
  signed_count: number
  required_count: number
}

export default function Documents() {
  const [docs, setDocs] = useState<Document[]>([])
  const [orgs, setOrgs] = useState<Org[]>([])
  const [loading, setLoading] = useState(true)
  const [showUpload, setShowUpload] = useState(false)
  const [error, setError] = useState('')
  const [success, setSuccess] = useState('')
  const [uploading, setUploading] = useState(false)
  const [selectedDoc, setSelectedDoc] = useState<Document | null>(null)
  const [assigning, setAssigning] = useState(false)
  const [assignForm, setAssignForm] = useState({
    org_ids: [] as string[],
    deadline: '',
  })

  const [uploadForm, setUploadForm] = useState({
    title: '',
    description: '',
    file: null as File | null,
  })

  const fetchData = async () => {
    try {
      const [docsRes, orgsRes] = await Promise.all([
        api.get('/documents/company'),
        api.get('/organizations'),
      ])
      setDocs(docsRes.data.items || [])
      setOrgs(orgsRes.data.items || [])
    } catch {
      setError('Failed to load documents')
    } finally {
      setLoading(false)
    }
  }

  useEffect(() => { fetchData() }, [])

  const handleUpload = async (e: React.FormEvent) => {
    e.preventDefault()
    if (!uploadForm.file) return
    setUploading(true)
    setError('')
    setSuccess('')

    const formData = new FormData()
    formData.append('title', uploadForm.title)
    if (uploadForm.description) formData.append('description', uploadForm.description)
    formData.append('file', uploadForm.file)

    try {
      await api.post('/documents', formData, {
        headers: { 'Content-Type': 'multipart/form-data' }
      })
      setSuccess('Document uploaded successfully')
      setUploadForm({ title: '', description: '', file: null })
      setShowUpload(false)
      fetchData()
    } catch (err: any) {
      setError(err.response?.data?.error || 'Upload failed')
    } finally {
      setUploading(false)
    }
  }

  const handleAssign = async (e: React.FormEvent) => {
    e.preventDefault()
    if (!selectedDoc) return
    setAssigning(true)
    setError('')

    try {
      // step 1 — assign document to orgs
      await api.post(`/documents/${selectedDoc.id}/assign`, {
        org_ids: assignForm.org_ids,
        deadline: assignForm.deadline
          ? new Date(assignForm.deadline).toISOString()
          : null,
      })

      // step 2 — create signing requests for all members in each org
      for (const orgId of assignForm.org_ids) {
        await api.post('/signing-requests', {
          document_id: selectedDoc.id,
          user_ids: [],
          org_id: orgId,
          deadline: assignForm.deadline
            ? new Date(assignForm.deadline).toISOString()
            : null,
        })
      }

      setSuccess(`Document assigned and signing requests created`)
      setSelectedDoc(null)
      setAssignForm({ org_ids: [], deadline: '' })
      fetchData()
    } catch (err: any) {
      setError(err.response?.data?.error || 'Failed to assign')
    } finally {
      setAssigning(false)
    }
  }

  const toggleOrg = (orgId: string) => {
    setAssignForm(prev => ({
      ...prev,
      org_ids: prev.org_ids.includes(orgId)
        ? prev.org_ids.filter(id => id !== orgId)
        : [...prev.org_ids, orgId]
    }))
  }
  const handleViewPdf = async (docId: string) => {
    try {
      const res = await api.get(`/documents/${docId}/file`, {
        responseType: 'blob'
      })
      const url = URL.createObjectURL(res.data)
      window.open(url, '_blank')
    } catch {
      alert('Failed to open PDF')
    }
  }

  return (
    <div>
      {/* Header */}
      <div className="flex items-center justify-between mb-6">
        <div>
          <h2 className="text-xl font-semibold text-gray-900">Documents</h2>
          <p className="text-sm text-gray-500 mt-1">Upload and manage documents for signing</p>
        </div>
        <button
          onClick={() => { setShowUpload(!showUpload); setError(''); setSuccess('') }}
          className="bg-blue-600 text-white px-4 py-2 rounded-lg text-sm font-medium hover:bg-blue-700 transition-colors"
        >
          {showUpload ? 'Cancel' : '+ Upload Document'}
        </button>
      </div>

      {error && (
        <div className="bg-red-50 text-red-600 text-sm px-4 py-3 rounded-lg mb-4">{error}</div>
      )}
      {success && (
        <div className="bg-green-50 text-green-700 text-sm px-4 py-3 rounded-lg mb-4">{success}</div>
      )}

      {/* Upload form */}
      {showUpload && (
        <div className="bg-white border border-gray-200 rounded-xl p-5 mb-6">
          <h3 className="text-sm font-semibold text-gray-900 mb-4">Upload document</h3>
          <form onSubmit={handleUpload} className="space-y-3">
            <div>
              <label className="block text-sm font-medium text-gray-700 mb-1">Title</label>
              <input
                value={uploadForm.title}
                onChange={e => setUploadForm({ ...uploadForm, title: e.target.value })}
                required
                className="w-full border border-gray-300 rounded-lg px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
                placeholder="Employment Contract"
              />
            </div>
            <div>
              <label className="block text-sm font-medium text-gray-700 mb-1">
                Description (optional)
              </label>
              <input
                value={uploadForm.description}
                onChange={e => setUploadForm({ ...uploadForm, description: e.target.value })}
                className="w-full border border-gray-300 rounded-lg px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
                placeholder="Standard employment agreement"
              />
            </div>
            <div>
              <label className="block text-sm font-medium text-gray-700 mb-1">
                PDF file (max 25MB)
              </label>
              <input
                type="file"
                accept=".pdf"
                onChange={e => setUploadForm({ ...uploadForm, file: e.target.files?.[0] || null })}
                required
                className="w-full text-sm text-gray-500 file:mr-3 file:py-2 file:px-4 file:rounded-lg file:border-0 file:text-sm file:font-medium file:bg-blue-50 file:text-blue-700 hover:file:bg-blue-100"
              />
            </div>
            <button
              type="submit"
              disabled={uploading}
              className="bg-blue-600 text-white px-4 py-2 rounded-lg text-sm font-medium hover:bg-blue-700 disabled:opacity-50 transition-colors"
            >
              {uploading ? 'Uploading...' : 'Upload'}
            </button>
          </form>
        </div>
      )}

      {/* Assign modal */}
      {selectedDoc && (
        <div className="fixed inset-0 bg-black bg-opacity-40 flex items-center justify-center z-50">
          <div className="bg-white rounded-xl p-6 w-full max-w-md shadow-xl">
            <h3 className="font-semibold text-gray-900 mb-1">Assign document</h3>
            <p className="text-sm text-gray-500 mb-4">{selectedDoc.title}</p>

            <form onSubmit={handleAssign} className="space-y-4">
              <div>
                <label className="block text-sm font-medium text-gray-700 mb-2">
                  Select organizations
                </label>
                <div className="space-y-2">
                  {orgs.map(org => (
                    <label key={org.id} className="flex items-center gap-2 cursor-pointer">
                      <input
                        type="checkbox"
                        checked={assignForm.org_ids.includes(org.id)}
                        onChange={() => toggleOrg(org.id)}
                        className="rounded"
                      />
                      <span className="text-sm text-gray-700">{org.name}</span>
                    </label>
                  ))}
                </div>
              </div>

              <div>
                <label className="block text-sm font-medium text-gray-700 mb-1">
                  Deadline (optional)
                </label>
                <input
                  type="datetime-local"
                  value={assignForm.deadline}
                  onChange={e => setAssignForm({ ...assignForm, deadline: e.target.value })}
                  className="w-full border border-gray-300 rounded-lg px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
                />
              </div>

              <div className="flex gap-3">
                <button
                  type="submit"
                  disabled={assigning || assignForm.org_ids.length === 0}
                  className="flex-1 bg-blue-600 text-white py-2 rounded-lg text-sm font-medium hover:bg-blue-700 disabled:opacity-50 transition-colors"
                >
                  {assigning ? 'Assigning...' : 'Assign'}
                </button>
                <button
                  type="button"
                  onClick={() => setSelectedDoc(null)}
                  className="flex-1 border border-gray-300 text-gray-700 py-2 rounded-lg text-sm font-medium hover:bg-gray-50 transition-colors"
                >
                  Cancel
                </button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* Documents list */}
      {loading ? (
        <div className="text-sm text-gray-500">Loading...</div>
      ) : docs.length === 0 ? (
        <div className="bg-white border border-gray-200 rounded-xl p-8 text-center">
          <p className="text-gray-500 text-sm">No documents yet. Upload your first one.</p>
        </div>
      ) : (
        <div className="space-y-3">
          {docs.map(doc => (
            <div key={doc.id} className="bg-white border border-gray-200 rounded-xl p-5">
              <div className="flex items-start justify-between">
                <div className="flex-1">
                  <div className="flex items-center gap-2 mb-1">
                    <h3 className="font-medium text-gray-900">{doc.title}</h3>
                    <span className={`text-xs px-2 py-0.5 rounded-full font-medium ${doc.status === 'active' ? 'bg-blue-50 text-blue-600' :
                      doc.status === 'completed' ? 'bg-green-50 text-green-700' :
                        'bg-orange-50 text-orange-600'
                      }`}>
                      {doc.status}
                    </span>
                  </div>
                  {doc.description && (
                    <p className="text-sm text-gray-500 mb-2">{doc.description}</p>
                  )}
                  <div className="flex items-center gap-4 text-xs text-gray-400">
                    <span>Signed: {doc.signed_count}/{doc.required_count}</span>
                    {doc.deadline && (
                      <span>Due: {new Date(doc.deadline).toLocaleDateString()}</span>
                    )}
                    <span>Uploaded: {new Date(doc.created_at).toLocaleDateString()}</span>
                  </div>
                </div>
                <div className="flex gap-2 ml-4">
                  <button
                    onClick={() => setSelectedDoc(doc)}
                    className="text-xs bg-blue-50 text-blue-600 px-3 py-1.5 rounded-lg hover:bg-blue-100 transition-colors"
                  >
                    Assign
                  </button>
                  <button
                    onClick={() => handleViewPdf(doc.id)}
                    className="text-xs bg-gray-50 text-gray-600 px-3 py-1.5 rounded-lg hover:bg-gray-100 transition-colors"
                  >
                    View PDF
                  </button>
                </div>
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  )
}