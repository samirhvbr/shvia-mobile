package cloud.blue3.shvia.drafts

import android.app.KeyguardManager
import android.content.Context
import android.os.Build
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.AtomicFile
import java.io.DataInputStream
import java.io.File
import java.security.KeyStore
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey

// Only the plugin's single storage executor may access these files.
internal class DraftStore(private val context: Context) {
    private val alias = "cloud.blue3.shvia.drafts.v1"
    private val directory = File(requireNotNull(context.noBackupFilesDir), "shvia-drafts-v1")

    init {
        check(directory.isDirectory || directory.mkdirs())
    }

    private fun requireUnlocked() {
        check(!requireNotNull(context.getSystemService(KeyguardManager::class.java)).isDeviceLocked)
    }

    private fun cipher(create: Boolean): DraftCipher {
        requireUnlocked()
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        val existing = store.getKey(alias, null)
        if (existing != null) return DraftCipher(existing as SecretKey)

        // A missing key with existing data is an error. Never replace a lost
        // key and then overwrite another account's only recoverable copy.
        check(create && requireNotNull(directory.list()).none { it.endsWith(".vault") || it.endsWith(".bak") })
        val spec = KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
            .setKeySize(256)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setRandomizedEncryptionRequired(true)
        // Earlier versions have key-loss and unlock bugs with this KeyStore option.
        if (Build.VERSION.SDK_INT >= 35) spec.setUnlockedDeviceRequired(true)
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        generator.init(spec.build())
        return DraftCipher(generator.generateKey())
    }

    private fun file(account: String): AtomicFile {
        checkAccount(account)
        return AtomicFile(File(directory, "$account.vault"))
    }

    private fun contents(file: AtomicFile): ByteArray? {
        // Opening restores the older Android .bak generation if needed.
        val name = file.baseFile.name
        if (requireNotNull(directory.list()).none { it == name || it == "$name.bak" }) return null
        return file.openRead().use { input ->
            val size = input.channel.size()
            require(size in 1L..MAX_SEALED.toLong())
            val bytes = ByteArray(size.toInt())
            DataInputStream(input).readFully(bytes)
            check(input.read() == -1)
            bytes
        }
    }

    fun read(account: String): String? {
        requireUnlocked()
        val bytes = contents(file(account)) ?: return null
        val result = cipher(create = false).open(account, bytes)
        requireUnlocked()
        return result
    }

    fun write(account: String, value: String) {
        val file = file(account)
        val bytes = cipher(create = true).seal(account, value)
        requireUnlocked()
        val stream = file.startWrite()
        try {
            stream.write(bytes)
            stream.fd.sync()
            file.finishWrite(stream)
        } catch (error: Exception) {
            file.failWrite(stream)
            throw error
        }
        // AtomicFile's commit has no success result. Confirm the actual bytes.
        check(bytes.contentEquals(contents(file)))
    }

    fun remove(account: String) {
        val file = file(account)
        file.delete()
        val name = file.baseFile.name
        check(requireNotNull(directory.list()).none { it == name || it == "$name.new" || it == "$name.bak" })
    }
}
