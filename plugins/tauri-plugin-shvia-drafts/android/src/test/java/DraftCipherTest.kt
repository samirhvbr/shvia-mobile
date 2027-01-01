package cloud.blue3.shvia.drafts

import java.io.ByteArrayInputStream
import java.security.GeneralSecurityException
import javax.crypto.KeyGenerator
import org.junit.Assert.*
import org.junit.Test

class DraftCipherTest {
    private val account = "ab01".repeat(16)
    private val other = "01cd".repeat(16)
    private fun cipher(): DraftCipher = DraftCipher(KeyGenerator.getInstance("AES").apply { init(256) }.generateKey())

    @Test fun unicodeAndRandomizedEncryption() {
        val cipher = cipher()
        val value = """{"draft":"ação 🌱"}"""
        val first = cipher.seal(account, value)
        val second = cipher.seal(account, value)
        assertFalse(first.contentEquals(second))
        assertEquals(value, cipher.open(account, first))
        assertEquals(value, cipher.open(account, second))
    }

    @Test fun wrongAccountMissingKeyAndCorruptionNeverReadAsText() {
        val cipher = cipher()
        val data = cipher.seal(account, "{}")
        assertThrows(GeneralSecurityException::class.java) { cipher.open(other, data) }
        assertThrows(GeneralSecurityException::class.java) { cipher().open(account, data) }
        data[data.lastIndex] = (data.last().toInt() xor 1).toByte()
        assertThrows(GeneralSecurityException::class.java) { cipher.open(account, data) }
        assertThrows(IllegalArgumentException::class.java) { cipher.open(account, byteArrayOf()) }
    }

    @Test fun boundedAccountAndUtf8Payload() {
        val cipher = cipher()
        val full = "🌱".repeat(MAX_VALUE / 4)
        assertEquals(MAX_SEALED, cipher.seal(account, full).size)
        assertThrows(IllegalArgumentException::class.java) { cipher.seal(account, full + "a") }
        assertThrows(IllegalArgumentException::class.java) { cipher.seal(account, "") }
        for (path in listOf("..", "a".repeat(63), "b".repeat(65), "/".repeat(64), "ç".repeat(64))) {
            assertThrows(IllegalArgumentException::class.java) { checkAccount(path) }
        }
    }

    @Test fun exactOriginsAndBoundedProof() {
        val origin = "https://ai.shvia.org"
        checkExchange(origin, account)
        checkExchange("https://ia.shvia.org", account)
        checkExchange("https://ia.blue3.com.br", account)
        assertThrows(IllegalArgumentException::class.java) { checkExchange("$origin/", account) }
        assertThrows(IllegalArgumentException::class.java) { checkExchange("http://ai.shvia.org", account) }
        assertThrows(IllegalArgumentException::class.java) { checkExchange(origin, "/".repeat(64)) }
        val full = "🌱".repeat(256)
        assertEquals(full, proofBody(ByteArrayInputStream(full.toByteArray())))
        assertThrows(IllegalArgumentException::class.java) { proofBody(ByteArrayInputStream(ByteArray(1025))) }
        assertThrows(IllegalArgumentException::class.java) { proofBody(ByteArrayInputStream(ByteArray(0))) }
    }
}
