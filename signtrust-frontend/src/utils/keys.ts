import { openDB } from 'idb'

const DB_NAME = 'signtrust-db'
const STORE_NAME = 'keys'

async function getDb() {
  return openDB(DB_NAME, 1, {
    upgrade(db) {
      if (!db.objectStoreNames.contains(STORE_NAME)) {
        db.createObjectStore(STORE_NAME)
      }
    },
  })
}

export async function saveKeyPair(
  privateKey: CryptoKey,
  publicKey: CryptoKey
) {
  const db = await getDb()

  await db.put(STORE_NAME, privateKey, 'privateKey')
  await db.put(STORE_NAME, publicKey, 'publicKey')
}

export async function loadKeyPair() {
  const db = await getDb()

  const privateKey = await db.get(STORE_NAME, 'privateKey')
  const publicKey = await db.get(STORE_NAME, 'publicKey')

  if (!privateKey || !publicKey) {
    return null
  }

  return {
    privateKey,
    publicKey,
  }
}

export async function generateAndStoreKeyPair() {
  const keyPair = await crypto.subtle.generateKey(
    {
      name: 'Ed25519',
    },
    true,
    ['sign', 'verify']
  )

  await saveKeyPair(
    keyPair.privateKey,
    keyPair.publicKey
  )

  return keyPair
}