// The interfaces of the Steam client that Samrr calls, declared the way a C++ compiler has to
// see them to lay their virtual tables out as the real client does.
//
// Only the order and the shape of the methods matter here. Each interface is declared up to
// the last method Samrr calls, and a method it never calls only keeps its place.
#pragma once

#include <cstdint>

using HSteamPipe = int32_t;
using HSteamUser = int32_t;
using SteamAPICall = uint64_t;

#pragma pack(push, 1)

// An account. It is a class with constructors and not a plain number, which is what makes a
// method that returns one return it the way it does on each platform.
class SteamId {
public:
    SteamId() : value_{0} {}
    explicit SteamId(uint64_t all) : value_{all} {}

    uint64_t all() const { return value_.all; }

private:
    union Value {
        uint64_t all;

        struct Parts {
            uint32_t account : 32;
            unsigned int instance : 20;
            unsigned int type : 4;
            unsigned int universe : 8;
        } parts;
    } value_;
};

#pragma pack(pop)

class IUser {
public:
    virtual HSteamUser GetHSteamUser() = 0;
    virtual bool BLoggedOn() = 0;
    virtual SteamId GetSteamID() = 0;
};

class IUserStats {
public:
    // Methods that share a name are why this is C++: compilers disagree on their order.
    virtual bool GetStat(const char* name, int32_t* value) = 0;
    virtual bool GetStat(const char* name, float* value) = 0;
    virtual bool SetStat(const char* name, int32_t value) = 0;
    virtual bool SetStat(const char* name, float value) = 0;
    virtual bool UpdateAvgRateStat(const char* name, float count, double length) = 0;
    virtual bool GetAchievement(const char* name, bool* achieved) = 0;
    virtual bool SetAchievement(const char* name) = 0;
    virtual bool ClearAchievement(const char* name) = 0;
    virtual bool GetAchievementAndUnlockTime(const char* name, bool* achieved, uint32_t* time) = 0;
    virtual bool StoreStats() = 0;
    virtual int GetAchievementIcon(const char* name) = 0;
    virtual const char* GetAchievementDisplayAttribute(const char* name, const char* key) = 0;
    virtual bool IndicateAchievementProgress(const char* name, uint32_t now, uint32_t max) = 0;
    virtual uint32_t GetNumAchievements() = 0;
    virtual const char* GetAchievementName(uint32_t index) = 0;
    virtual SteamAPICall RequestUserStats(SteamId user) = 0;
    virtual bool GetUserStat(SteamId user, const char* name, int32_t* value) = 0;
    virtual bool GetUserStat(SteamId user, const char* name, float* value) = 0;
    virtual bool GetUserAchievement(SteamId user, const char* name, bool* achieved) = 0;
    virtual bool GetUserAchievementAndUnlockTime(
        SteamId user, const char* name, bool* achieved, uint32_t* time) = 0;
    virtual bool ResetAllStats(bool achievements_too) = 0;
    virtual SteamAPICall FindOrCreateLeaderboard(const char* name, int sort, int display) = 0;
    virtual SteamAPICall FindLeaderboard(const char* name) = 0;
    virtual const char* GetLeaderboardName(uint64_t board) = 0;
    virtual int GetLeaderboardEntryCount(uint64_t board) = 0;
    virtual int GetLeaderboardSortMethod(uint64_t board) = 0;
    virtual int GetLeaderboardDisplayType(uint64_t board) = 0;
    virtual SteamAPICall DownloadLeaderboardEntries(
        uint64_t board, int request, int start, int end) = 0;
    virtual SteamAPICall DownloadLeaderboardEntriesForUsers(
        uint64_t board, SteamId* users, int count) = 0;
    virtual bool GetDownloadedLeaderboardEntry(
        uint64_t entries, int index, void* entry, int32_t* details, int length) = 0;
    virtual SteamAPICall UploadLeaderboardScore(
        uint64_t board, int method, int32_t score, const int32_t* details, int length) = 0;
    virtual SteamAPICall AttachLeaderboardUGC(uint64_t board, uint64_t content) = 0;
    virtual SteamAPICall GetNumberOfCurrentPlayers() = 0;
    virtual SteamAPICall RequestGlobalAchievementPercentages() = 0;
    virtual int GetMostAchievedAchievementInfo(
        char* name, uint32_t length, float* percent, bool* achieved) = 0;
    virtual int GetNextMostAchievedAchievementInfo(
        int previous, char* name, uint32_t length, float* percent, bool* achieved) = 0;
    virtual bool GetAchievementAchievedPercent(const char* name, float* percent) = 0;
};

class IAppData {
public:
    virtual int GetAppData(uint32_t app, const char* key, char* value, int length) = 0;
};

class IApps {
public:
    virtual bool BIsSubscribed() = 0;
    virtual bool BIsLowViolence() = 0;
    virtual bool BIsCybercafe() = 0;
    virtual bool BIsVACBanned() = 0;
    virtual const char* GetCurrentGameLanguage() = 0;
    virtual const char* GetAvailableGameLanguages() = 0;
    virtual bool BIsSubscribedApp(uint32_t app) = 0;
};

class IUtils {
public:
    virtual uint32_t GetSecondsSinceAppActive() = 0;
    virtual uint32_t GetSecondsSinceComputerActive() = 0;
    virtual int GetConnectedUniverse() = 0;
    virtual uint32_t GetServerRealTime() = 0;
    virtual const char* GetIPCountry() = 0;
    virtual bool GetImageSize(int image, uint32_t* width, uint32_t* height) = 0;
    virtual bool GetImageRGBA(int image, uint8_t* pixels, int length) = 0;
    virtual bool GetCSERIPPort(uint32_t* address, uint16_t* port) = 0;
    virtual uint8_t GetCurrentBatteryPower() = 0;
    virtual uint32_t GetAppID() = 0;
};

class IClient {
public:
    virtual HSteamPipe CreateSteamPipe() = 0;
    virtual bool BReleaseSteamPipe(HSteamPipe pipe) = 0;
    virtual HSteamUser ConnectToGlobalUser(HSteamPipe pipe) = 0;
    virtual HSteamUser CreateLocalUser(HSteamPipe* pipe, int account_type) = 0;
    virtual void ReleaseUser(HSteamPipe pipe, HSteamUser user) = 0;
    virtual IUser* GetISteamUser(HSteamUser user, HSteamPipe pipe, const char* version) = 0;
    virtual void* GetISteamGameServer(HSteamUser user, HSteamPipe pipe, const char* version) = 0;
    virtual void SetLocalIPBinding(uint32_t address, uint16_t port) = 0;
    virtual void* GetISteamFriends(HSteamUser user, HSteamPipe pipe, const char* version) = 0;
    virtual IUtils* GetISteamUtils(HSteamPipe pipe, const char* version) = 0;
    virtual void* GetISteamMatchmaking(HSteamUser user, HSteamPipe pipe, const char* version) = 0;
    virtual void* GetISteamMatchmakingServers(
        HSteamUser user, HSteamPipe pipe, const char* version) = 0;
    virtual void* GetISteamGenericInterface(
        HSteamUser user, HSteamPipe pipe, const char* version) = 0;
    virtual IUserStats* GetISteamUserStats(
        HSteamUser user, HSteamPipe pipe, const char* version) = 0;
    virtual void* GetISteamGameServerStats(
        HSteamUser user, HSteamPipe pipe, const char* version) = 0;
    virtual void* GetISteamApps(HSteamUser user, HSteamPipe pipe, const char* version) = 0;
};

// What the client tells its callers about, one at a time.
//
// The client packs these to 8 bytes on Windows and to 4 elsewhere.
#if defined(_WIN32)
#pragma pack(push, 8)
#else
#pragma pack(push, 4)
#endif

struct CallbackMessage {
    HSteamUser user;
    int kind;
    uint8_t* data;
    int length;
};

struct StatsReceived {
    static constexpr int kKind = 1101;

    uint64_t game;
    int result;
    SteamId user;
};

struct CallCompleted {
    static constexpr int kKind = 703;

    uint64_t call;
    int kind;
    uint32_t length;
};

struct StatsStored {
    static constexpr int kKind = 1102;

    uint64_t game;
    int result;
};

#pragma pack(pop)
