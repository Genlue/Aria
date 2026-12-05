package com.aria.music

import android.app.Application
import coil.ImageLoader
import coil.ImageLoaderFactory
import coil.disk.DiskCache
import coil.memory.MemoryCache
import com.aria.music.data.AriaRepository
import com.aria.music.data.FavoriteCacheManager
import com.aria.music.lx.LxRuntimeEngine
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi

class AriaApplication : Application(), ImageLoaderFactory {
    lateinit var repository: AriaRepository
        private set
    lateinit var favoriteCache: FavoriteCacheManager
        private set
    lateinit var lxEngine: LxRuntimeEngine
        private set

    override fun onCreate() {
        super.onCreate()
        repository = AriaRepository(this)
        favoriteCache = FavoriteCacheManager(this)
        lxEngine = LxRuntimeEngine(this) { reqJson ->
            repository.httpProxyJson(reqJson)
        }
    }

    @OptIn(ExperimentalCoroutinesApi::class)
    override fun newImageLoader(): ImageLoader {
        return ImageLoader.Builder(this)
            .memoryCache {
                MemoryCache.Builder(this)
                    .maxSizePercent(0.25)
                    .build()
            }
            .diskCache {
                DiskCache.Builder()
                    .directory(cacheDir.resolve("image_cache"))
                    .maxSizeBytes(160L * 1024L * 1024L)
                    .build()
            }
            .allowRgb565(true)
            .allowHardware(true)
            .respectCacheHeaders(false)
            .fetcherDispatcher(Dispatchers.IO.limitedParallelism(4))
            .decoderDispatcher(Dispatchers.Default.limitedParallelism(2))
            .crossfade(false)
            .build()
    }
}
