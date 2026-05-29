import { useState } from 'react'
import { useNavigate, Link } from 'react-router-dom'
import api from '../../api/client'
import AuthLayout from '../../components/AuthLayout'

export default function Register() {
  const navigate = useNavigate()

  const [form, setForm] = useState({
    company_name: '',
    domain: '',
    full_name: '',
    email: '',
    password: '',
  })
  const [error, setError] = useState('')
  const [loading, setLoading] = useState(false)

  const handleChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    setForm({ ...form, [e.target.name]: e.target.value })
  }

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault()
    setError('')
    setLoading(true)

    try {
      await api.post('/auth/register', form)
      navigate('/login')
    } catch (err: any) {
      setError(err.response?.data?.error || 'Registration failed')
    } finally {
      setLoading(false)
    }
  }

  return (
    <AuthLayout title="Create your workspace" subtitle="Register your company on SignTrust">
      {error && (
        <div className="mb-4 rounded-lg border border-red-200 bg-red-50 px-4 py-3 text-sm text-red-700">
          {error}
        </div>
      )}

      <form onSubmit={handleSubmit} className="space-y-4">
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <div>
            <label className="label">Company name</label>
            <input name="company_name" value={form.company_name} onChange={handleChange} required className="input" placeholder="Acme Corp" />
          </div>
          <div>
            <label className="label">Company domain</label>
            <input name="domain" value={form.domain} onChange={handleChange} required className="input" placeholder="acme.com" />
          </div>
        </div>

        <div>
          <label className="label">Your full name</label>
          <input name="full_name" value={form.full_name} onChange={handleChange} required className="input" placeholder="Jane Doe" />
        </div>

        <div>
          <label className="label">Email</label>
          <input name="email" type="email" value={form.email} onChange={handleChange} required className="input" placeholder="jane@acme.com" />
        </div>

        <div>
          <label className="label">Password</label>
          <input name="password" type="password" value={form.password} onChange={handleChange} required minLength={8} className="input" placeholder="Min 8 characters" />
        </div>

        <button type="submit" disabled={loading} className="btn-primary w-full py-2.5">
          {loading ? 'Creating account...' : 'Create account'}
        </button>
      </form>

      <p className="mt-6 text-center text-sm text-slate-500">
        Already have an account?{' '}
        <Link to="/login" className="font-medium text-brand-700 hover:underline">
          Sign in
        </Link>
      </p>
    </AuthLayout>
  )
}