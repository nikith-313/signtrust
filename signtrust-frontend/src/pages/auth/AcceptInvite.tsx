import { useState } from 'react'
import { useNavigate, useSearchParams } from 'react-router-dom'
import api from '../../api/client'
import AuthLayout from '../../components/AuthLayout'

export default function AcceptInvite() {
  const [searchParams] = useSearchParams()
  const token = searchParams.get('token') || ''
  const navigate = useNavigate()

  const [password, setPassword] = useState('')
  const [confirm, setConfirm] = useState('')
  const [error, setError] = useState('')
  const [success, setSuccess] = useState('')
  const [loading, setLoading] = useState(false)

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault()
    setError('')

    if (password !== confirm) {
      setError('Passwords do not match')
      return
    }
    if (password.length < 8) {
      setError('Password must be at least 8 characters')
      return
    }

    setLoading(true)
    try {
      const res = await api.post('/auth/accept-invite', {
        token,
        new_password: password,
      })
      setSuccess(`Welcome ${res.data.email}! Your account is ready.`)
      setTimeout(() => navigate('/login'), 2000)
    } catch (err: any) {
      setError(err.response?.data?.error || 'Failed to accept invite')
    } finally {
      setLoading(false)
    }
  }

  if (!token) {
    return (
      <AuthLayout title="Invalid invite link" subtitle="This invite link is missing or invalid.">
        <p className="text-center text-sm text-slate-500">
          Please contact your administrator to receive a new invitation.
        </p>
      </AuthLayout>
    )
  }

  return (
    <AuthLayout title="Activate your account" subtitle="Set your password to get started">
      {error && (
        <div className="mb-4 rounded-lg border border-red-200 bg-red-50 px-4 py-3 text-sm text-red-700">{error}</div>
      )}
      {success && (
        <div className="mb-4 rounded-lg border border-green-200 bg-green-50 px-4 py-3 text-sm text-green-700">
          {success} Redirecting to login...
        </div>
      )}

      {!success && (
        <form onSubmit={handleSubmit} className="space-y-4">
          <div>
            <label className="label">New password</label>
            <input type="password" value={password} onChange={e => setPassword(e.target.value)} required minLength={8} className="input" placeholder="Min 8 characters" />
          </div>
          <div>
            <label className="label">Confirm password</label>
            <input type="password" value={confirm} onChange={e => setConfirm(e.target.value)} required className="input" placeholder="Repeat password" />
          </div>
          <button type="submit" disabled={loading} className="btn-primary w-full py-2.5">
            {loading ? 'Activating...' : 'Activate account'}
          </button>
        </form>
      )}
    </AuthLayout>
  )
}