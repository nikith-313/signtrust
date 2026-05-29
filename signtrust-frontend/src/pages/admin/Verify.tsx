import { useState, useEffect } from 'react'
import api from '../../api/client'

interface Document {
  id: string
  title: string
  description: string | null
  status: string
  created_at: string
  signed_count: number
  required_count: number
}

interface VerifyResult {
  document_id: string
  signer_id: string
  is_valid: boolean
  signed_at: string
  message: string
  reason: string
}

export default function Verify() {
  const [docs, setDocs] = useState<Document[]>([])
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState('')
  const [verifying, setVerifying] = useState<string | null>(null)
  const [results, setResults] = useState<Record<string, VerifyResult[]>>({})
  const [members, setMembers] = useState<Record<string, string>>({})

  useEffect(() => {
    const fetchData = async () => {
      try {
        const [docsRes, membersRes] = await Promise.all([
          api.get('/documents/company?limit=100'),
          api.get('/members?limit=100'),
        ])
        setDocs(docsRes.data.items || [])

        // build a map of user_id -> full_name
        const memberMap: Record<string, string> = {}
        for (const m of membersRes.data.items || []) {
          memberMap[m.user_id] = m.full_name
        }
        setMembers(memberMap)
      } catch {
        setError('Failed to load documents')
      } finally {
        setLoading(false)
      }
    }
    fetchData()
  }, [])

  const handleVerify = async (docId: string) => {
    setVerifying(docId)
    setError('')
    try {
      const res = await api.get(`/documents/${docId}/verify`)
      setResults(prev => ({ ...prev, [docId]: res.data }))
    } catch (err: any) {
      setError(err.response?.data?.error || 'Verification failed')
    } finally {
      setVerifying(null)
    }
  }

  return (
    <div>
      <div className="mb-6">
        <h2 className="text-xl font-semibold text-gray-900">Verify Signatures</h2>
        <p className="text-sm text-gray-500 mt-1">
          Cryptographically verify Ed25519 signatures on documents
        </p>
      </div>

      {error && (
        <div className="bg-red-50 text-red-600 text-sm px-4 py-3 rounded-lg mb-4">{error}</div>
      )}

      {loading ? (
        <div className="text-sm text-gray-500">Loading...</div>
      ) : docs.length === 0 ? (
        <div className="bg-white border border-gray-200 rounded-xl p-8 text-center">
          <p className="text-gray-500 text-sm">No documents yet.</p>
        </div>
      ) : (
        <div className="space-y-4">
          {docs.map(doc => (
            <div key={doc.id} className="bg-white border border-gray-200 rounded-xl p-5">
              {/* Document header */}
              <div className="flex items-start justify-between mb-3">
                <div>
                  <h3 className="font-medium text-gray-900">{doc.title}</h3>
                  {doc.description && (
                    <p className="text-sm text-gray-500 mt-0.5">{doc.description}</p>
                  )}
                  <div className="flex items-center gap-3 mt-1">
                    <span className="text-xs text-gray-400">
                      {new Date(doc.created_at).toLocaleDateString()}
                    </span>
                    <span className="text-xs text-gray-500">
                      Signed: {doc.signed_count}/{doc.required_count}
                    </span>
                    {doc.signed_count > 0 && doc.required_count > 0 && (
                      <span className="text-xs text-blue-600 font-medium">
                        {Math.round((doc.signed_count / doc.required_count) * 100)}% complete
                      </span>
                    )}
                  </div>
                </div>
                <button
                  onClick={() => handleVerify(doc.id)}
                  disabled={verifying === doc.id || doc.signed_count === 0}
                  className="text-xs bg-blue-600 text-white px-3 py-1.5 rounded-lg hover:bg-blue-700 disabled:opacity-50 transition-colors"
                >
                  {verifying === doc.id ? 'Verifying...' : 'Verify Signatures'}
                </button>
              </div>

              {/* Progress bar */}
              {doc.required_count > 0 && (
                <div className="mb-3">
                  <div className="w-full bg-gray-100 rounded-full h-1.5">
                    <div
                      className="bg-blue-600 h-1.5 rounded-full transition-all"
                      style={{
                        width: `${Math.round((doc.signed_count / doc.required_count) * 100)}%`
                      }}
                    />
                  </div>
                </div>
              )}

              {/* Verification results */}
              {results[doc.id] && (
                <div className="mt-3 border-t border-gray-100 pt-3">
                  <p className="text-xs font-medium text-gray-500 uppercase mb-2">
                    Verification Results
                  </p>
                  {results[doc.id].length === 0 ? (
                    <p className="text-sm text-gray-400">No signatures found for this document.</p>
                  ) : (
                    <div className="space-y-2">
                      {results[doc.id].map((r, i) => (
                        <div
                          key={i}
                          className={`flex items-center justify-between px-3 py-2 rounded-lg ${
                            r.is_valid ? 'bg-green-50' : 'bg-red-50'
                          }`}
                        >
                          <div>
                            <p className="text-sm font-medium text-gray-900">
                              {members[r.signer_id] || r.signer_id.slice(0, 8) + '...'}
                            </p>
                            <p className="text-xs text-gray-500">
                              Signed {new Date(r.signed_at).toLocaleString()}
                            </p>
                          </div>
                          <div className="text-right">
                            <span className={`text-xs font-medium px-2 py-1 rounded-full ${
                              r.is_valid
                                ? 'bg-green-100 text-green-700'
                                : 'bg-red-100 text-red-600'
                            }`}>
                              {r.is_valid ? '✓ Valid' : '✗ Invalid'}
                            </span>
                            {!r.is_valid && (
                              <p className="text-xs text-red-400 mt-0.5">{r.reason}</p>
                            )}
                          </div>
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              )}
            </div>
          ))}
        </div>
      )}
    </div>
  )
}