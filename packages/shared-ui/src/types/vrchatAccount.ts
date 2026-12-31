export interface VrchatAccountState {
  canVerify: boolean
  account: {
    vrchatId: string
    displayName: string
    verified: boolean
    code: string | null
    codeExpiresAt: number | null
  } | null
}

export interface VrchatIdentity {
  id: string
  name: string
}

export type VrchatAccountRequest = (method: 'GET' | 'POST' | 'PUT' | 'DELETE', path: string, body?: { profile: string }) => Promise<VrchatAccountState>
