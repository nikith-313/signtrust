import { useState, useEffect } from 'react'
import api from '../../api/client'
import {
    loadKeyPair,
    generateAndStoreKeyPair,
} from '../../utils/keys'

interface SigningRequest {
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

interface CheckState {
    read: boolean
    binding: boolean
    undone: boolean
}

export default function Inbox() {
    const [requests, setRequests] = useState<SigningRequest[]>([])
    const [loading, setLoading] = useState(true)
    const [error, setError] = useState('')
    const [signing, setSigning] = useState<string | null>(null)
    const [success, setSuccess] = useState('')
    const [confirmDoc, setConfirmDoc] = useState<string | null>(null)
    const [checked, setChecked] = useState<CheckState>({
        read: false,
        binding: false,
        undone: false,
    })

    const fetchRequests = async () => {
        try {
            const res = await api.get('/signing-requests/mine')
            setRequests(res.data.items || [])
        } catch {
            setError('Failed to load inbox')
        } finally {
            setLoading(false)
        }
    }

    useEffect(() => { fetchRequests() }, [])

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

    const handleSign = async (docId: string) => {
        setSigning(docId)
        setError('')
        setSuccess('')

        try {
            // fetch the document file
            const fileRes = await api.get(`/documents/${docId}/file`, {
                responseType: 'arraybuffer'
            })
            const fileBytes = new Uint8Array(fileRes.data)

            // compute SHA-256 hash of the document
            const hashBuffer = await crypto.subtle.digest('SHA-256', fileBytes)
            const hashBytes = new Uint8Array(hashBuffer)

            // load existing key pair or generate a new one
            let keyPair = await loadKeyPair()
            if (!keyPair) {
                keyPair = await generateAndStoreKeyPair()
            }

            // sign the hash
            const signature = await crypto.subtle.sign(
                { name: 'Ed25519' },
                keyPair.privateKey,
                hashBytes
            )

            // export public key
            const publicKeyBytes = await crypto.subtle.exportKey('raw', keyPair.publicKey)

            // convert to base64
            const signatureB64 = btoa(String.fromCharCode(...new Uint8Array(signature)))
            const publicKeyB64 = btoa(String.fromCharCode(...new Uint8Array(publicKeyBytes)))

            // submit to backend
            const res = await api.post(`/documents/${docId}/sign`, {
                signature_bytes: signatureB64,
                public_key: publicKeyB64,
            })

            if (res.data.already_signed) {
                setSuccess('You already signed this document.')
            } else {
                setSuccess('Document signed successfully!')
            }

            fetchRequests()
        } catch (err: any) {
            setError(err.response?.data?.error || 'Signing failed')
        } finally {
            setSigning(null)
        }
    }

    const allChecked = checked.read && checked.binding && checked.undone
    const pending = requests.filter(r => r.status === 'pending')
    const completed = requests.filter(r => r.status === 'signed')

    return (
        <div>
            <div className="mb-6">
                <h2 className="text-xl font-semibold text-gray-900">My Inbox</h2>
                <p className="text-sm text-gray-500 mt-1">Documents waiting for your signature</p>
            </div>

            {error && (
                <div className="bg-red-50 text-red-600 text-sm px-4 py-3 rounded-lg mb-4">{error}</div>
            )}
            {success && (
                <div className="bg-green-50 text-green-700 text-sm px-4 py-3 rounded-lg mb-4">{success}</div>
            )}

            {loading ? (
                <div className="text-sm text-gray-500">Loading...</div>
            ) : (
                <>
                    {/* Pending */}
                    <h3 className="text-sm font-semibold text-gray-700 mb-3">
                        Pending ({pending.length})
                    </h3>

                    {pending.length === 0 ? (
                        <div className="bg-white border border-gray-200 rounded-xl p-8 text-center mb-6">
                            <p className="text-gray-500 text-sm">No pending documents. You're all caught up!</p>
                        </div>
                    ) : (
                        <div className="space-y-3 mb-6">
                            {pending.map(req => (
                                <div key={req.request_id} className="bg-white border border-gray-200 rounded-xl p-5">
                                    <div className="flex items-start justify-between">
                                        <div className="flex-1">
                                            <h3 className="font-medium text-gray-900 mb-1">{req.title}</h3>
                                            {req.description && (
                                                <p className="text-sm text-gray-500 mb-2">{req.description}</p>
                                            )}
                                            <div className="flex items-center gap-4 text-xs text-gray-400">
                                                <span>From: {req.requested_by_name}</span>
                                                {req.deadline && (
                                                    <span className="text-orange-500">
                                                        Due: {new Date(req.deadline).toLocaleDateString()}
                                                    </span>
                                                )}
                                                <span>{new Date(req.created_at).toLocaleDateString()}</span>
                                            </div>
                                        </div>
                                        <div className="flex gap-2 ml-4">
                                            <button
                                                onClick={() => handleViewPdf(req.document_id)}
                                                className="text-xs bg-gray-50 text-gray-600 px-3 py-1.5 rounded-lg hover:bg-gray-100 transition-colors"
                                            >
                                                View PDF
                                            </button>
                                            <button
                                                onClick={() => {
                                                    setConfirmDoc(req.document_id)
                                                    setChecked({ read: false, binding: false, undone: false })
                                                }}
                                                disabled={signing === req.document_id}
                                                className="text-xs bg-blue-600 text-white px-3 py-1.5 rounded-lg hover:bg-blue-700 disabled:opacity-50 transition-colors"
                                            >
                                                {signing === req.document_id ? 'Signing...' : 'Sign'}
                                            </button>
                                        </div>
                                    </div>
                                </div>
                            ))}
                        </div>
                    )}

                    {/* Completed */}
                    {completed.length > 0 && (
                        <>
                            <h3 className="text-sm font-semibold text-gray-700 mb-3">
                                Signed ({completed.length})
                            </h3>
                            <div className="space-y-3">
                                {completed.map(req => (
                                    <div key={req.request_id} className="bg-white border border-gray-200 rounded-xl p-5 opacity-60">
                                        <div className="flex items-center justify-between">
                                            <div>
                                                <h3 className="font-medium text-gray-900">{req.title}</h3>
                                                <p className="text-xs text-gray-400 mt-1">
                                                    Signed on {new Date(req.created_at).toLocaleDateString()}
                                                </p>
                                            </div>
                                            <span className="text-xs bg-green-50 text-green-700 px-2 py-1 rounded-full font-medium">
                                                Signed
                                            </span>
                                        </div>
                                    </div>
                                ))}
                            </div>
                        </>
                    )}
                </>
            )}

            {/* Signing confirmation modal */}
            {confirmDoc && (
                <div className="fixed inset-0 bg-black bg-opacity-50 flex items-center justify-center z-50">
                    <div className="bg-white rounded-xl p-6 w-full max-w-md shadow-xl">
                        <h3 className="font-semibold text-gray-900 mb-1">
                            Confirm your signature
                        </h3>
                        <p className="text-sm text-gray-500 mb-5">
                            Please confirm you have read and understood this document before signing.
                        </p>

                        <div className="space-y-3 mb-6">
                            <label className="flex items-start gap-3 cursor-pointer">
                                <input
                                    type="checkbox"
                                    checked={checked.read}
                                    onChange={e => setChecked({ ...checked, read: e.target.checked })}
                                    className="mt-0.5 rounded"
                                />
                                <span className="text-sm text-gray-700">
                                    I have read and understood the contents of this document.
                                </span>
                            </label>
                            <label className="flex items-start gap-3 cursor-pointer">
                                <input
                                    type="checkbox"
                                    checked={checked.binding}
                                    onChange={e => setChecked({ ...checked, binding: e.target.checked })}
                                    className="mt-0.5 rounded"
                                />
                                <span className="text-sm text-gray-700">
                                    I agree that my electronic signature is legally binding.
                                </span>
                            </label>
                            <label className="flex items-start gap-3 cursor-pointer">
                                <input
                                    type="checkbox"
                                    checked={checked.undone}
                                    onChange={e => setChecked({ ...checked, undone: e.target.checked })}
                                    className="mt-0.5 rounded"
                                />
                                <span className="text-sm text-gray-700">
                                    I understand this action cannot be undone.
                                </span>
                            </label>
                        </div>

                        <div className="flex gap-3">
                            <button
                                onClick={async () => {
                                    const docId = confirmDoc
                                    setConfirmDoc(null)
                                    if (docId) await handleSign(docId)
                                }}
                                disabled={!allChecked || signing === confirmDoc}
                                className="flex-1 bg-blue-600 text-white py-2 rounded-lg text-sm font-medium hover:bg-blue-700 disabled:opacity-50 transition-colors"
                            >
                                {signing === confirmDoc ? 'Signing...' : 'Confirm and Sign'}
                            </button>
                            <button
                                onClick={() => setConfirmDoc(null)}
                                className="flex-1 border border-gray-300 text-gray-700 py-2 rounded-lg text-sm font-medium hover:bg-gray-50 transition-colors"
                            >
                                Cancel
                            </button>
                        </div>
                    </div>
                </div>
            )}
        </div>
    )
}