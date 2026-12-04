import Foundation
import ServiceManagement

enum LaunchAtLoginManager {
    static var isEnabled: Bool {
        SMAppService.mainApp.status == .enabled
    }

    static var statusDescription: String {
        switch SMAppService.mainApp.status {
        case .enabled:
            return "Включён"
        case .requiresApproval:
            return "Требует подтверждения в Системных настройках"
        case .notRegistered:
            return "Выключен"
        case .notFound:
            return "Запустите из TinyDictate.app (в папке «Программы»)"
        @unknown default:
            return "Неизвестно"
        }
    }

    @discardableResult
    static func setEnabled(_ enabled: Bool) -> Error? {
        do {
            if enabled {
                try SMAppService.mainApp.register()
            } else {
                try SMAppService.mainApp.unregister()
            }
            return nil
        } catch {
            return error
        }
    }
}
