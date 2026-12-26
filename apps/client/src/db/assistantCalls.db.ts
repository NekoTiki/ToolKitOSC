import type { McpCall } from '@renderer/lib/tauri-bridge'
import type { Table } from 'dexie'
import Dexie from 'dexie'

export interface AssistantCall extends McpCall {
  id?: number
  recap: string
  createdAt: number
}

export class AssistantCallsDB extends Dexie {
  calls!: Table<AssistantCall, number>

  constructor() {
    super('AssistantCallsDB')

    this.version(1).stores({ calls: '++id, client, createdAt, [client+createdAt], [client+outcome]' })
  }
}

export const db = new AssistantCallsDB()
