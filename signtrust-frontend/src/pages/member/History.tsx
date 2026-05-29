import { useState, useEffect } from 'react'
import api from '../../api/client'

interface SignedItem {
    request_id: string
    document_id: string
    title: string
    description: string | null
    file_hash: string
    status: string
    deadline: string | null
    created_at: string
    requested_by_name: string
}

export default function History() {
    const [items, setItems] = useState<SignedItem[]>([])
    const [loading, setLoading] = useState(true)
    const [error, setError] = useState('')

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

    useEffect(() => {
        const fetch = async () => {
            try {
                const res = await api.get('/signing-requests/mine?limit=100')
                const all = res.data.items || []
                setItems(all.filter((r: SignedItem) => r.status === 'signed'))
            } catch {
                setError('Failed to load history')
            } finally {
                setLoading(false)
            }
        }
        fetch()
    }, [])

    return (
        <div>
            <div className="mb-6">
                <h2 className="text-xl font-semibold text-gray-900">Signed History</h2>
                <p className="text-sm text-gray-500 mt-1">Documents you have signed</p>
            </div>

            {error && (
                <div className="bg-red-50 text-red-600 text-sm px-4 py-3 rounded-lg mb-4">{error}</div>
            )}

            {loading ? (
                <div className="text-sm text-gray-500">Loading...</div>
            ) : items.length === 0 ? (
                <div className="bg-white border border-gray-200 rounded-xl p-8 text-center">
                    <p className="text-gray-500 text-sm">You haven't signed any documents yet.</p>
                </div>
            ) : (
                <div className="bg-white border border-gray-200 rounded-xl overflow-hidden">
                    <table className="w-full text-sm">
                        <thead className="bg-gray-50 border-b border-gray-200">
                            <tr>
                                <th className="text-left px-5 py-3 text-xs font-medium text-gray-500 uppercase">Document</th>
                                <th className="text-left px-5 py-3 text-xs font-medium text-gray-500 uppercase">Requested by</th>
                                <th className="text-left px-5 py-3 text-xs font-medium text-gray-500 uppercase">Date</th>
                                <th className="text-left px-5 py-3 text-xs font-medium text-gray-500 uppercase">Hash</th>
                                <th className="px-5 py-3"></th>
                            </tr>
                        </thead>
                        <tbody className="divide-y divide-gray-100">
                            {items.map(item => (
                                <tr key={item.request_id} className="hover:bg-gray-50">
                                    <td className="px-5 py-3">
                                        <p className="font-medium text-gray-900">{item.title}</p>
                                        {item.description && (
                                            <p className="text-xs text-gray-400 mt-0.5">{item.description}</p>
                                        )}
                                    </td>
                                    <td className="px-5 py-3 text-gray-500">{item.requested_by_name}</td>
                                    <td className="px-5 py-3 text-gray-500">
                                        {new Date(item.created_at).toLocaleDateString()}
                                    </td>
                                    <td className="px-5 py-3">
                                        <span className="font-mono text-xs text-gray-400">
                                            {item.file_hash.slice(0, 16)}...
                                        </span>
                                    </td>
                                    <td className="px-5 py-3 text-right">
                                        <div className="flex items-center justify-end gap-2">
                                            <button
                                                onClick={() => handleViewPdf(item.document_id)}
                                                className="text-xs bg-gray-50 text-gray-600 px-3 py-1.5 rounded-lg hover:bg-gray-100 transition-colors"
                                            >
                                                View PDF
                                            </button>
                                            <span className="text-xs bg-green-50 text-green-700 px-2 py-1 rounded-full font-medium">
                                                Signed
                                            </span>
                                        </div>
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