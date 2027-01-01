package cloud.blue3.shvia.drafts

import java.io.InputStream
import javax.crypto.Cipher
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

internal const val MAX_VALUE = 4 * 1024 * 1024
internal const val MAX_PROOF = 1024
private const val IV_BYTES = 12
private const val TAG_BYTES = 16
internal const val MAX_SEALED = MAX_VALUE + IV_BYTES + TAG_BYTES

internal fun checkAccount(key: String) {
    require(key.length == 64 && key.all { it in '0'..'9' || it in 'a'..'f' })
}

internal fun checkExchange(origin: String, ticket: String) {
    require(origin == "https://ai.shvia.org" || origin == "https://ia.shvia.org" || origin == "https://ia.blue3.com.br")
    require(ticket.length == 64 && ticket.all { it in '0'..'9' || it in 'a'..'f' || it in 'A'..'F' })
}

internal fun proofBody(stream: InputStream): String {
    val bytes = ByteArray(MAX_PROOF + 1)
    var count = 0
    while (count < bytes.size) {
        val size = stream.read(bytes, count, bytes.size - count)
        if (size < 0) break
        count += size
    }
    require(count in 1..MAX_PROOF)
    return bytes.decodeToString(0, count, throwOnInvalidSequence = true)
}

// The provider generates the IV. The account and format are authenticated
// alongside the ciphertext, so a vault cannot be moved to another account.
internal class DraftCipher(private val secret: SecretKey) {
    private fun aad(account: String): ByteArray {
        checkAccount(account)
        return "shvia-drafts-v1:$account".encodeToByteArray()
    }

    fun seal(account: String, value: String): ByteArray {
        val bytes = value.encodeToByteArray(throwOnInvalidSequence = true)
        try {
            require(bytes.size in 1..MAX_VALUE)
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.ENCRYPT_MODE, secret)
            val iv = cipher.iv
            check(iv.size == IV_BYTES)
            cipher.updateAAD(aad(account))
            return iv + cipher.doFinal(bytes)
        } finally {
            bytes.fill(0)
        }
    }

    fun open(account: String, sealed: ByteArray): String {
        require(sealed.size in (IV_BYTES + TAG_BYTES + 1)..MAX_SEALED)
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, secret, GCMParameterSpec(TAG_BYTES * 8, sealed, 0, IV_BYTES))
        cipher.updateAAD(aad(account))
        val bytes = cipher.doFinal(sealed, IV_BYTES, sealed.size - IV_BYTES)
        return try {
            bytes.decodeToString(throwOnInvalidSequence = true)
        } finally {
            bytes.fill(0)
        }
    }
}
