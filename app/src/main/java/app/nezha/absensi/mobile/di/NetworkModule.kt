package app.nezha.absensi.mobile.di
import app.nezha.absensi.mobile.BuildConfig
import app.nezha.absensi.mobile.data.SessionStore
import app.nezha.absensi.mobile.data.remote.Api
import dagger.Module
import dagger.Provides
import dagger.hilt.InstallIn
import dagger.hilt.components.SingletonComponent
import java.util.concurrent.TimeUnit
import javax.inject.Singleton
import okhttp3.OkHttpClient
import retrofit2.Retrofit
import retrofit2.converter.gson.GsonConverterFactory
@Module @InstallIn(SingletonComponent::class)
object NetworkModule {
    @Provides @Singleton fun okHttp(session: SessionStore): OkHttpClient =
        OkHttpClient.Builder()
            .connectTimeout(10, TimeUnit.SECONDS)
            .readTimeout(30, TimeUnit.SECONDS).writeTimeout(60, TimeUnit.SECONDS)
            .retryOnConnectionFailure(true)
            .addInterceptor { chain ->
                val builder = chain.request().newBuilder()
                    .header("Accept", "application/json")
                session.cachedToken?.let { builder.header("Authorization", "Bearer $it") }
                chain.proceed(builder.build())
            }.build()
    @Provides @Singleton fun api(client: OkHttpClient): Api =
        Retrofit.Builder().baseUrl(BuildConfig.API_BASE).client(client)
            .addConverterFactory(GsonConverterFactory.create()).build().create(Api::class.java)
}
