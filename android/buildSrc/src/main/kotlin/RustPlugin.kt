import com.android.build.api.dsl.ApplicationExtension
import org.gradle.api.DefaultTask
import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.kotlin.dsl.configure
import org.gradle.kotlin.dsl.get

const val TASK_GROUP = "rust"

open class RustConfig {
    var rootDirRel: String = ".."
}

class BuildRustTask : DefaultTask() {
    var target: String = ""
    var release: Boolean = false

    @org.gradle.api.tasks.TaskAction
    fun buildRust() {
        val arguments = mutableListOf("android", "build", target)
        if (release) arguments.add("--release")
        project.exec {
            executable = "cargo"
            args = arguments
        }
    }
}

class RustPlugin : Plugin<Project> {
    override fun apply(project: Project) = with(project) {
        val config = extensions.create("rust", RustConfig::class.java)
        val abis = listOf("arm64-v8a", "armeabi-v7a", "x86", "x86_64")
        val arches = listOf("arm64", "arm", "x86", "x86_64")
        val targets = listOf(
            "aarch64-linux-android",
            "armv7-linux-androideabi",
            "i686-linux-android",
            "x86_64-linux-android"
        )

        extensions.configure<ApplicationExtension> {
            flavorDimensions.add("abi")
            productFlavors {
                create("universal") {
                    dimension = "abi"
                    ndk { abiFilters.addAll(abis) }
                }
                arches.forEachIndexed { index, arch ->
                    create(arch) {
                        dimension = "abi"
                        ndk { abiFilters.add(abis[index]) }
                    }
                }
            }
        }

        afterEvaluate {
            listOf("debug", "release").forEach { buildType ->
                val suffix = buildType.replaceFirstChar { it.uppercase() }
                val aggregate = tasks.maybeCreate("rustBuildUniversal$suffix", DefaultTask::class.java)
                aggregate.group = TASK_GROUP
                tasks["mergeUniversal${suffix}JniLibFolders"].dependsOn(aggregate)
                targets.forEachIndexed { index, target ->
                    val arch = arches[index].replaceFirstChar { it.uppercase() }
                    val rustTask = tasks.register("rustBuild$arch$suffix", BuildRustTask::class.java) {
                        this.target = target
                        this.release = buildType == "release"
                    }
                    aggregate.dependsOn(rustTask)
                    tasks["merge$arch${suffix}JniLibFolders"].dependsOn(rustTask)
                }
            }
        }
    }
}
