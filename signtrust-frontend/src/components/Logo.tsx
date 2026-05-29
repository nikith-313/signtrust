import { Link } from 'react-router-dom'

interface LogoProps {
  to?: string
  size?: 'sm' | 'md' | 'lg'
  variant?: 'dark' | 'light'
  showText?: boolean
}

const sizeMap = {
  sm: { box: 'h-7 w-7', text: 'text-base' },
  md: { box: 'h-9 w-9', text: 'text-lg' },
  lg: { box: 'h-11 w-11', text: 'text-xl' },
}

export default function Logo({ to = '/', size = 'md', variant = 'dark', showText = true }: LogoProps) {
  const { box, text } = sizeMap[size]
  const textColor = variant === 'light' ? 'text-white' : 'text-slate-900'

  const content = (
    <span className="inline-flex items-center gap-2.5">
      <span
        className={`${box} relative inline-flex items-center justify-center rounded-xl bg-brand-gradient shadow-soft`}
        aria-hidden="true"
      >
        <svg viewBox="0 0 24 24" fill="none" className="h-1/2 w-1/2 text-white">
          <path
            d="M5 14c2 2 4 3 6.5 3 1.8 0 3-.7 3-2 0-2.8-8-1.7-8-6 0-2.2 2-3.8 4.8-3.8 1.7 0 3.3.5 4.7 1.4"
            stroke="currentColor"
            strokeWidth="2.2"
            strokeLinecap="round"
          />
        </svg>
        <span className="absolute -bottom-1 -right-1 h-3 w-3 rounded-full bg-accent-400 ring-2 ring-white" />
      </span>
      {showText && (
        <span className={`font-bold tracking-tight ${text} ${textColor}`}>
          Sign<span className="text-brand-600">Trust</span>
        </span>
      )}
    </span>
  )

  if (!to) return content
  return <Link to={to} className="inline-flex items-center">{content}</Link>
}
