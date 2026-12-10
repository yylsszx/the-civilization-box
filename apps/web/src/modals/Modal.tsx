// Modal shell shared by the five panels.

import { ReactNode } from 'react'
import { t } from '../i18n'

export default function Modal({
  title,
  onClose,
  children,
  wide,
}: {
  title: string
  onClose(): void
  children: ReactNode
  wide?: boolean
}) {
  return (
    <div className="px-modal-backdrop" onClick={(e) => e.target === e.currentTarget && onClose()}>
      <div className="px-modal px-panel px-notch" style={wide ? { maxWidth: 1040 } : undefined}>
        <div className="modal-head">
          <span className="px-title">{title}</span>
          <button className="px-btn" onClick={onClose}>
            ✕ {t('modal.close')}
          </button>
        </div>
        <div className="modal-body px-inset">{children}</div>
      </div>
    </div>
  )
}
